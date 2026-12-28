//! Synthesised sound. Tables describe sounds as short lists of voices.
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::mpsc::{channel, Receiver, Sender};

#[derive(Clone, Copy, Debug)]
pub enum Wave {
    Sine,
    Tri,
    Square,
    /// Noise through a low-pass at `f` hertz.
    Noise,
    /// Two-operator FM: modulator ratio and depth.
    Fm(f32, f32),
}

#[derive(Clone, Copy, Debug)]
pub struct Voice {
    pub wave: Wave,
    pub f: f32,
    /// Frequency reached at the end of the note.
    pub to: f32,
    pub dur: f32,
    pub vol: f32,
    pub delay: f32,
    /// Fraction of the note spent fading in.
    pub attack: f32,
}
pub fn note(wave: Wave, f: f32, dur: f32, vol: f32) -> Voice {
    Voice { wave, f, to: f, dur, vol, delay: 0.0, attack: 0.0 }
}
impl Voice {
    pub fn to(mut self, f: f32) -> Voice {
        self.to = f;
        self
    }
    pub fn at(mut self, d: f32) -> Voice {
        self.delay = d;
        self
    }
    pub fn swell(mut self, a: f32) -> Voice {
        self.attack = a;
        self
    }
}

struct Live {
    n: Voice,
    t: f32,
    ph: f32,
    pm: f32,
    lp: f32,
}

pub struct Mixer {
    rx: Receiver<Voice>,
    live: Vec<Live>,
    seed: u32,
    dt: f32,
}

impl Mixer {
    pub fn new(rx: Receiver<Voice>, rate: f32) -> Mixer {
        Mixer { rx, live: Vec::with_capacity(64), seed: 0x1234567, dt: 1.0 / rate }
    }

    pub fn pull(&mut self) {
        while let Ok(n) = self.rx.try_recv() {
            // Capacity is fixed: the audio thread never allocates.
            if self.live.len() == self.live.capacity() {
                self.live.swap_remove(0);
            }
            self.live.push(Live { n, t: -n.delay, ph: 0.0, pm: 0.0, lp: 0.0 });
        }
    }

    pub fn sample(&mut self) -> f32 {
        use std::f32::consts::TAU;
        let mut out = 0.0;
        let mut i = 0;
        while i < self.live.len() {
            let l = &mut self.live[i];
            l.t += self.dt;
            if l.t < 0.0 {
                i += 1;
                continue;
            }
            let k = l.t / l.n.dur;
            if k >= 1.0 {
                self.live.swap_remove(i);
                continue;
            }
            let f = l.n.f + (l.n.to - l.n.f) * k;
            l.ph = (l.ph + f * self.dt).fract();
            let s = match l.n.wave {
                Wave::Sine => (l.ph * TAU).sin(),
                Wave::Tri => 4.0 * (l.ph - 0.5).abs() - 1.0,
                Wave::Square => {
                    if l.ph < 0.5 { 0.5 } else { -0.5 }
                }
                Wave::Noise => {
                    self.seed ^= self.seed << 13;
                    self.seed ^= self.seed >> 17;
                    self.seed ^= self.seed << 5;
                    let w = self.seed as f32 / u32::MAX as f32 * 2.0 - 1.0;
                    l.lp += (w - l.lp) * (f * TAU * self.dt).min(1.0);
                    l.lp * 1.6
                }
                Wave::Fm(r, d) => {
                    l.pm = (l.pm + f * r * self.dt).fract();
                    ((l.ph + (l.pm * TAU).sin() * d * (1.0 - k) / TAU) * TAU).sin()
                }
            };
            let env = if k < l.n.attack { k / l.n.attack } else { (1.0 - k) * (1.0 - k) };
            // A 2 ms ramp removes the click at note start.
            out += s * env * l.n.vol * (l.t * 500.0).min(1.0);
            i += 1;
        }
        (out * 0.5).tanh()
    }
}

pub struct Audio {
    tx: Option<Sender<Voice>>,
    _stream: Option<cpal::Stream>,
    pub muted: bool,
}

impl Audio {
    /// Opens the default output, or stays silent when there is none.
    pub fn open() -> Audio {
        match Self::try_open() {
            Some((tx, s)) => Audio { tx: Some(tx), _stream: Some(s), muted: false },
            None => Audio { tx: None, _stream: None, muted: false },
        }
    }

    fn try_open() -> Option<(Sender<Voice>, cpal::Stream)> {
        let dev = cpal::default_host().default_output_device()?;
        let sup = dev.default_output_config().ok()?;
        let mut cfg: cpal::StreamConfig = sup.config();
        cfg.buffer_size = cpal::BufferSize::Fixed(512);
        for c in [cfg.clone(), sup.config()] {
            let (tx, rx) = channel();
            let ch = c.channels as usize;
            let mut m = Mixer::new(rx, c.sample_rate as f32);
            let s = dev.build_output_stream::<f32, _, _>(
                c,
                move |d: &mut [f32], _: &_| {
                    m.pull();
                    for fr in d.chunks_mut(ch) {
                        fr.fill(m.sample());
                    }
                },
                |_| {},
                None,
            );
            if let Ok(s) = s {
                if s.play().is_ok() {
                    return Some((tx, s));
                }
            }
        }
        None
    }

    pub fn working(&self) -> bool {
        self.tx.is_some()
    }

    pub fn play(&self, notes: &mut Vec<Voice>) {
        for n in notes.drain(..) {
            if let (Some(tx), false) = (&self.tx, self.muted) {
                let _ = tx.send(n);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn voices_sound_then_end() {
        let (tx, rx) = channel();
        let mut m = Mixer::new(rx, 48000.0);
        for w in [Wave::Sine, Wave::Tri, Wave::Square, Wave::Noise, Wave::Fm(2.0, 3.0)] {
            tx.send(note(w, 440.0, 0.1, 0.5)).unwrap();
        }
        m.pull();
        let peak = (0..4800).map(|_| m.sample().abs()).fold(0.0, f32::max);
        assert!(peak > 0.1 && peak <= 1.0, "{peak}");
        for _ in 0..100 {
            m.sample();
        }
        assert!(m.live.is_empty());
    }
}
