//! Gather: the ball is molten glass; its heat changes how it plays.
use crate::audio::{note, Voice, Wave::*};
use crate::physics::*;
use crate::ascii::{Ascii, Tone::*};
use crate::kit::{row, stack, Spec};
use crate::table::*;

static META: Meta = Meta {
    key: "gather",
    name: "Gather",
    how: &[
        "hot glass is heavy, cold is",
        "lively. heat it top left,",
        "blow a bottle, then anneal",
        "in the right lane. three",
        "vessels make a multiball.",
    ],
    tint: 0xab8f7c,
};
const FIRE: V2 = v(72.0, 240.0);
const POTS: [V2; 2] = [v(225.0, 205.0), v(330.0, 195.0)];
const BOTTLE: u32 = 100;
const POT: u32 = 110;
const FURNACE: u32 = 120;
const COOL: u32 = 121;
const PIPE: u32 = 122;
const BENCH: u32 = 123;

#[derive(Default)]
pub struct Gather {
    bottles: Bank,
    pipe: Spinner,
    hold: Holder,
    /// 0 gather, 1 blow, 2 anneal.
    step: usize,
    vessels: u32,
    made: u32,
    roar: f32,
    bench: usize,
    puffing: bool,
}

impl Table for Gather {
    fn meta(&self) -> &'static Meta {
        &META
    }

    fn build(&mut self, g: &mut Core) {
        g.frame(Top::Arch, [Sling::Posts, Sling::Triangle]);
        // Furnace hearth, open to the right.
        g.wall(&[v(20.0, 262.0), v(128.0, 290.0)]);
        // Annealing lane down the right side.
        g.wall(&[v(404.0, 600.0), v(424.0, 550.0), v(424.0, 330.0), v(412.0, 275.0), v(390.0, 240.0)]);
        g.wall(&[v(70.0, 570.0), v(70.0, 430.0)]);
        // Fires across at the bottles and up towards the furnace.
        g.w.upper(v(402.0, 612.0), -1.0, 44.0);
        // The blowpipe bench: a target that slides across the middle.
        self.bench = g.add(Col::circ(v(251.0, 560.0), 15.0).kick(420.0).tag(BENCH));
        let b: Vec<_> = (0..5)
            .map(|i| {
                let p = v(165.0, 372.0).lerp(v(365.0, 322.0), i as f32 / 5.0);
                (p, p + v(33.0, -8.2))
            })
            .collect();
        self.bottles = Bank::new(g, BOTTLE, &b);
        for (i, p) in POTS.iter().enumerate() {
            g.add(Col::circ(*p, 26.0).kick(620.0).tag(POT + i as u32));
        }
        g.sensor(FIRE, 28.0, FURNACE);
        g.sensor(v(453.0, 430.0), 25.0, COOL);
        g.sensor(v(46.0, 500.0), 20.0, PIPE);
    }

    fn force(&self, b: &Ball, mode: Option<usize>) -> V2 {
        // Hot glass sags: heavier, with a little drag.
        let rain = if mode == Some(2) && b.p.x < 482.0 { -GRAVITY * 0.35 } else { 0.0 };
        // The bellows blow up the left lane.
        let lane = b.p.x < 67.0 && (420.0..640.0).contains(&b.p.y);
        let rain = rain - if self.puffing && lane { 2_300.0 } else { 0.0 };
        v(-b.v.x * 0.12 * b.heat, GRAVITY * 0.16 * (b.heat - 0.4) + rain)
    }

    fn on_hit(&mut self, g: &mut Core, tag: u32, ball: u32, _at: V2) {
        let heat = g.ball(ball).map_or(0.5, |b| b.heat);
        match tag {
            BOTTLE..=104 => {
                let Some(done) = self.bottles.hit(g, tag) else { return };
                g.voices.push(note(Fm(3.5, 1.5), 1900.0 - 1100.0 * heat, 0.5, 0.3));
                if g.multi && heat > 0.8 {
                    g.jackpot(40_000);
                } else {
                    g.pay(1_000);
                }
                if self.step == 1 && heat >= 0.3 {
                    self.step = 2;
                    // Amber glass blows best; white-hot glass slumps.
                    let fine = heat < 0.85;
                    g.pay(if fine { 9_000 } else { 3_000 });
                    g.say(if fine { "FINE WORK - ANNEAL" } else { "BLOWN - NOW ANNEAL" });
                    g.sfx.push(Sfx::Award);
                }
                if done {
                    g.mult = (g.mult + 1).min(8);
                    g.pay(10_000);
                    g.say(format!("SHELF CLEARED {}X", g.mult));
                }
            }
            POT | 111 => {
                g.pay(250);
                if let Some(b) = g.ball(ball) {
                    b.heat = (b.heat + 0.06).min(1.0);
                }
                g.sfx.push(Sfx::Bumper);
            }
            FURNACE => {
                self.hold.grab(g, ball, FIRE, 0.7);
                g.pay(500);
                g.sfx.push(Sfx::Lock);
                if self.step == 0 {
                    self.step = 1;
                    g.say("GATHERED");
                }
            }
            COOL => {
                if let Some(b) = g.ball(ball) {
                    b.heat = (b.heat - 0.45).max(0.0);
                }
                g.pay(1_000);
                g.voices.push(note(Noise, 6000.0, 0.5, 0.35).to(2500.0));
                if self.step == 2 {
                    self.step = 0;
                    self.vessels += 1;
                    self.made += 1;
                    g.pay(15_000);
                    if self.vessels == 3 && !g.multi {
                        self.vessels = 0;
                        for (i, h) in [1.0, 0.05].into_iter().enumerate() {
                            let id = g.spawn(v(110.0 + 40.0 * i as f32, 150.0), v(180.0, -80.0));
                            if let Some(b) = g.ball(id) {
                                b.heat = h;
                            }
                        }
                        g.start_multi("FULL KILN");
                    } else {
                        self.vessels = self.vessels.min(2);
                        g.say(format!("VESSEL {} DONE", self.made));
                        g.sfx.push(Sfx::Award);
                    }
                }
            }
            PIPE => self.pipe.push(g, ball),
            BENCH => {
                g.pay(600);
                g.sfx.push(Sfx::Target);
            }
            _ => {}
        }
    }

    fn update(&mut self, g: &mut Core, dt: f32) {
        g.score += self.pipe.update(g, dt) * 200;
        self.bottles.update(g, dt);
        let on = g.t % 6.0 < 3.0;
        if on && !self.puffing {
            g.voices.push(note(Noise, 300.0, 1.4, 0.12).to(700.0).swell(0.5));
        }
        self.puffing = on;
        let q = g.t * 0.8;
        g.w.cols[self.bench].shape = Shape::Circ(v(251.0 + 85.0 * q.sin(), 565.0 + 18.0 * (q * 2.0).sin()));
        let (fire, snap) = (g.mode_is(0), g.mode_is(1));
        for b in &mut g.w.balls {
            if b.held {
                b.heat = (b.heat + dt * 1.6).min(1.0);
            } else if !Core::in_lane(b) {
                b.heat = (b.heat - dt * 0.055).max(0.0);
            }
            // Flash fire keeps everything hot; a cold snap freezes it.
            if fire {
                b.heat = b.heat.max(0.9);
            } else if snap {
                b.heat = b.heat.min(0.1);
            }
            b.bounce = 1.7 - 1.05 * b.heat;
        }
        for id in self.hold.due(g, dt) {
            let (x, y) = (g.range(260.0, 640.0), g.range(-360.0, -120.0));
            if let Some(b) = g.ball(id) {
                b.v = v(x, y);
                b.heat = 1.0;
            }
        }
        self.roar -= dt;
        if self.roar <= 0.0 {
            self.roar = 2.6;
            g.voices.push(note(Noise, 130.0, 3.4, 0.3).swell(0.5));
        }
    }

    fn multi_end(&mut self, g: &mut Core) {
        g.say("KILN CLOSED");
    }

    fn kit(&self) -> Spec {
        // Beads cool in strings across the floor.
        let mut t: Vec<V2> = (0..13).map(|i| v(110.0 + i as f32 * 23.0, 440.0 + (i as f32 - 6.0).powi(2) * 0.9)).collect();
        t.extend(row(v(130.0, 612.0), v(340.0, 612.0), 10));
        t.extend(row(v(150.0, 712.0), v(352.0, 712.0), 10));
        t.extend(row(v(160.0, 140.0), v(400.0, 140.0), 10));
        Spec {
            word: "glass",
            letters: row(v(143.0, 662.0), v(323.0, 662.0), 5),
            trail: t,
            trail_name: "beads",
            trail_ch: b':',
            drift_name: "sparks",
            drift_ch: b'*',
            drift: (v(245.0, 530.0), v(140.0, 100.0)),
            pegs: vec![v(145.0, 520.0), v(200.0, 460.0), v(300.0, 460.0), v(130.0, 350.0), v(380.0, 285.0), v(180.0, 285.0), v(120.0, 620.0), v(200.0, 630.0), v(385.0, 440.0), v(280.0, 120.0), v(170.0, 150.0), v(385.0, 150.0), v(230.0, 400.0), v(320.0, 400.0), v(110.0, 400.0)],
            rails: vec![(v(150.0, 585.0), v(175.0, 595.0)), (v(235.0, 310.0), v(260.0, 300.0))],
            standups: stack(417.0, 380.0, 3),
            tunnel_name: "ladle",
            tunnel: (v(105.0, 470.0), v(85.0, 200.0)),
            exit: v(-20.0, 60.0),
        }
    }

    fn modes(&self) -> &'static [Mode; 4] {
        &[
            Mode { name: "flash fire", hint: "crucibles", secs: 40.0, goal: 6, tags: &[110, 111] },
            Mode { name: "cold snap", hint: "bottles, on ice", secs: 40.0, goal: 3, tags: &[100, 101, 102, 103, 104] },
            Mode { name: "glass rain", hint: "anything up high", secs: 40.0, goal: 8, tags: &[100, 101, 102, 103, 104, 110, 111] },
            Mode { name: "quench run", hint: "lane, pipe or bench", secs: 45.0, goal: 4, tags: &[121, 122, 123] },
        ]
    }
    fn starts(&self) -> &'static [u32] {
        &[122, 123]
    }
    fn finale(&self) -> &'static str {
        "masterpiece"
    }
    fn skills(&self) -> &'static [u32] {
        &[110, 111, 120]
    }

    fn draw(&self, a: &mut Ascii, g: &Core) {
        for k in 0..4 {
            let y = 620.0 - ((k as f32 * 45.0 + g.t * 90.0) % 180.0);
            if self.puffing {
                a.put(v(38.0 + (k % 2) as f32 * 14.0, y), b'\'', Mid);
            }
        }
        a.text(v(45.0, 650.0), if self.puffing { "<=>" } else { "<->" }, Dim);
        let hot = self.step == 0 || g.skill == Some(FURNACE);
        a.text(FIRE, "{##}", if hot { Tint } else { Mid });
        for y in [540.0, 470.0, 390.0, 320.0] {
            a.put(v(453.0, y), b'^', if self.step == 2 { Tint } else { Dim });
        }
        let ch = [b'-', b'\\', b'|', b'/'][(self.pipe.a.abs() * 2.0) as usize % 4];
        a.put(v(46.0, 500.0), ch, Mid);
        for i in 0..3 {
            let on = i < self.vessels;
            a.put(v(215.0 + i as f32 * 36.0, 470.0), if on { b'U' } else { b'.' }, if on { High } else { Dim });
        }
        if self.step == 1 {
            a.text(v(265.0, 385.0), "^ ^ ^", Tint);
        }
    }


    fn sound(&self, s: Sfx) -> Vec<Voice> {
        let glass = |f: f32, d: f32, vol: f32| note(Fm(3.5, 1.2), f, d, vol);
        match s {
            Sfx::Bumper => vec![note(Sine, 130.0, 0.14, 0.6).to(70.0), note(Noise, 700.0, 0.12, 0.45)],
            Sfx::Sling => vec![note(Noise, 2200.0, 0.06, 0.4), note(Sine, 170.0, 0.08, 0.5).to(80.0)],
            Sfx::Target => vec![note(Noise, 6000.0, 0.04, 0.35)],
            Sfx::Lane => vec![glass(1319.0, 0.4, 0.25)],
            Sfx::Spin => vec![glass(1760.0, 0.06, 0.15)],
            Sfx::Lock => vec![note(Noise, 180.0, 0.9, 0.9).to(900.0).swell(0.5)],
            Sfx::Award => arp(Fm(3.5, 1.2), &[988.0, 1319.0, 1568.0], 0.09, 0.6, 0.3),
            Sfx::Jackpot => {
                let mut o = arp(Fm(3.5, 1.4), &[784.0, 988.0, 1175.0, 1568.0, 1976.0, 2349.0], 0.06, 0.8, 0.28);
                o.push(note(Noise, 200.0, 0.8, 0.8).to(1500.0));
                o
            }
            Sfx::Multi => {
                let mut o = arp(Fm(3.5, 1.4), &[392.0, 494.0, 587.0, 784.0, 988.0, 1175.0], 0.11, 0.9, 0.3);
                o.push(note(Noise, 100.0, 1.8, 1.0).to(1200.0).swell(0.5));
                o
            }
            Sfx::Drain => vec![
                note(Noise, 7000.0, 0.25, 0.5),
                glass(2100.0, 0.3, 0.3),
                glass(1480.0, 0.35, 0.3).at(0.06),
                glass(1110.0, 0.5, 0.3).at(0.14),
            ],
            Sfx::Save => arp(Fm(3.5, 1.0), &[1175.0, 1568.0], 0.1, 0.4, 0.3),
            Sfx::Over => arp(Fm(3.5, 1.4), &[784.0, 659.0, 494.0, 392.0], 0.25, 0.9, 0.35),
            _ => cabinet(s),
        }
    }

    fn status(&self, g: &Core) -> Vec<(String, bool)> {
        let h = g.w.balls.iter().filter(|b| !Core::in_lane(b)).map(|b| b.heat).fold(0.0, f32::max);
        let mood = if h > 0.8 { "white hot" } else if h >= 0.3 { "amber" } else { "cold" };
        let mut o = vec![(format!("Glass: {:>3.0}% {mood}", h * 100.0), h >= 0.3)];
        for (i, s) in ["Heat in the furnace", "Blow a bottle", "Anneal: right lane"].iter().enumerate() {
            o.push((format!("{} {s}", i + 1), self.step == i));
        }
        o.push((format!("Vessels: {}/3", self.vessels), self.vessels > 0));
        if g.multi {
            o.push(("Jackpot: white-hot hit".into(), true));
        }
        o
    }
}
