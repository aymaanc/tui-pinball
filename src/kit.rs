//! Playfield furniture every table has, in its own arrangement: a trail to
//! clear, a word to spell, things to catch, and targets that light a tunnel.
use crate::ascii::{Ascii, Tone::*};
use crate::physics::*;
use crate::table::{commas, Core, Holder, Sfx};

pub const STANDUP: u32 = 150;
/// Tags from here belong to each table's own toy.
pub const TOY: u32 = 160;

pub struct Spec {
    pub word: &'static str,
    /// Where each letter lies.
    pub letters: Vec<V2>,
    pub trail: Vec<V2>,
    pub trail_name: &'static str,
    pub trail_ch: u8,
    pub drift_name: &'static str,
    pub drift_ch: u8,
    /// Centre and reach of the drifting things.
    pub drift: (V2, V2),
    /// Plain obstacles. Any that would pinch the ball are left out.
    pub pegs: Vec<V2>,
    pub rails: Vec<(V2, V2)>,
    pub standups: Vec<(V2, V2)>,
    pub tunnel_name: &'static str,
    pub tunnel: (V2, V2),
    /// Speed on leaving the tunnel.
    pub exit: V2,
}

/// Evenly spaced points.
pub fn row(a: V2, b: V2, n: usize) -> Vec<V2> {
    (0..n).map(|i| a.lerp(b, i as f32 / (n.max(2) - 1) as f32)).collect()
}
/// A vertical run of targets facing the table.
pub fn stack(x: f32, y: f32, n: usize) -> Vec<(V2, V2)> {
    (0..n).map(|i| y + i as f32 * 32.0).map(|y| (v(x, y), v(x, y + 24.0))).collect()
}

/// Whether a ball fits between a new obstacle and everything already there.
fn clear(g: &Core, p: V2, r: f32) -> bool {
    let room = r + 2.0 * BALL_R + 4.0;
    g.w.cols.iter().all(|c| {
        let q = match c.shape {
            Shape::Circ(q) => q,
            Shape::Seg(a, b) => {
                let e = b - a;
                a + e * ((p - a).dot(e) / e.dot(e).max(1e-6)).clamp(0.0, 1.0)
            }
        };
        (p - q).len() > room + c.rad
    })
}

#[cfg(test)]
thread_local! {
    /// Obstacles left out while searching for ones that block a shot.
    pub static SKIP: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(vec![]) };
}
#[cfg(test)]
fn skipped(i: usize) -> bool {
    SKIP.with(|s| s.borrow().contains(&i))
}

const DRIFTERS: usize = 5;

pub struct Kit {
    s: Spec,
    spelled: Vec<bool>,
    words: u32,
    eaten: Vec<bool>,
    clears: u32,
    /// Seconds until each drifter returns; zero while it is out.
    gone: [f32; DRIFTERS],
    caught: u32,
    lit: Vec<bool>,
    tunnel_lit: bool,
    cool: f32,
    travel: Holder,
    last: Vec<(u32, V2)>,
    t: f32,
}

impl Kit {
    pub fn new(s: Spec, g: &mut Core) -> Kit {
        assert_eq!(s.word.len(), s.letters.len());
        for (i, (a, b)) in s.standups.iter().enumerate() {
            g.add(Col::seg(*a, *b, 4.0).tag(STANDUP + i as u32));
        }
        for (_i, &(a, b)) in s.rails.iter().enumerate() {
            #[cfg(test)]
            if skipped(100 + _i) {
                continue;
            }
            if [a, a.lerp(b, 0.5), b].iter().all(|p| clear(g, *p, 3.0)) {
                g.add(Col::seg(a, b, 3.0).rest(0.6).solid());
            }
        }
        for (_i, &p) in s.pegs.iter().enumerate() {
            #[cfg(test)]
            if skipped(_i) {
                continue;
            }
            if clear(g, p, 5.0) {
                g.add(Col::circ(p, 5.0).rest(0.75).solid());
            }
        }
        Kit {
            spelled: vec![false; s.word.len()],
            eaten: vec![false; s.trail.len()],
            lit: vec![false; s.standups.len()],
            words: 0,
            clears: 0,
            gone: [0.0; DRIFTERS],
            caught: 0,
            tunnel_lit: false,
            cool: 0.0,
            travel: Holder::default(),
            last: vec![],
            t: 0.0,
            s,
        }
    }

    fn drifter(&self, i: usize) -> V2 {
        let (c, r) = self.s.drift;
        let k = i as f32 * 1.9;
        let q = self.t * (0.35 + 0.06 * i as f32);
        c + v(r.x * (q + k).sin(), r.y * (q * 1.6 + k * 2.3).cos())
    }

    pub fn hit(&mut self, g: &mut Core, tag: u32) {
        let Some(i) = tag.checked_sub(STANDUP).map(|i| i as usize) else { return };
        if i >= self.lit.len() {
            return;
        }
        g.pay(if self.lit[i] { 200 } else { 1_000 });
        g.sfx.push(Sfx::Target);
        self.lit[i] = true;
        if self.lit.iter().all(|l| *l) {
            self.lit.fill(false);
            self.tunnel_lit = true;
            g.say(format!("{} is lit", self.s.tunnel_name));
            g.sfx.push(Sfx::Award);
        }
    }

    pub fn update(&mut self, g: &mut Core, dt: f32) {
        self.t += dt;
        self.cool -= dt;
        for x in &mut self.gone {
            *x = (*x - dt).max(0.0);
        }
        for id in self.travel.due(g, dt) {
            let e = self.s.exit + v(g.range(-40.0, 40.0), 0.0);
            if let Some(b) = g.ball(id) {
                b.v = e;
            }
        }
        let now: Vec<(u32, V2)> =
            g.w.balls.iter().filter(|b| !b.held && !Core::in_lane(b)).map(|b| (b.id, b.p)).collect();
        for &(id, p) in &now {
            // Test the whole path since the last frame, not just its end.
            let from = self.last.iter().find(|l| l.0 == id).map_or(p, |l| l.1);
            let from = if (p - from).len() < 90.0 { from } else { p };
            let near = |q: V2, r: f32| {
                let e = p - from;
                let u = ((q - from).dot(e) / e.dot(e).max(1e-6)).clamp(0.0, 1.0);
                (from + e * u - q).len() < r
            };
            if g.tilted {
                continue;
            }
            for i in 0..self.s.trail.len() {
                if !self.eaten[i] && near(self.s.trail[i], 13.0) {
                    self.eaten[i] = true;
                    g.pay(150);
                }
            }
            for i in 0..self.spelled.len() {
                if !self.spelled[i] && near(self.s.letters[i], 14.0) {
                    self.spelled[i] = true;
                    g.pay(500);
                    g.sfx.push(Sfx::Lane);
                }
            }
            for i in 0..DRIFTERS {
                if self.gone[i] == 0.0 && near(self.drifter(i), 17.0) {
                    self.gone[i] = 5.0;
                    self.caught += 1;
                    g.pay(1_000);
                    g.sfx.push(Sfx::Lane);
                    if self.caught % 5 == 0 {
                        g.double = 20.0;
                        g.say("double scoring");
                        g.sfx.push(Sfx::Award);
                    }
                }
            }
            if self.cool <= 0.0 && near(self.s.tunnel.0, 14.0) {
                self.cool = 1.5;
                self.travel.grab(g, id, self.s.tunnel.1, 0.6);
                g.sfx.push(Sfx::Lock);
                if self.tunnel_lit {
                    self.tunnel_lit = false;
                    g.pay(15_000);
                    g.say(format!("{} 15,000", self.s.tunnel_name));
                } else {
                    g.pay(1_000);
                }
            }
        }
        self.last = now;
        if self.eaten.iter().all(|e| *e) {
            self.eaten.fill(false);
            self.clears += 1;
            let n = 20_000 * self.clears as u64;
            g.pay(n);
            g.say(format!("all {}: {}", self.s.trail_name, commas(n)));
            g.sfx.push(Sfx::Award);
        }
        if self.spelled.iter().all(|e| *e) {
            self.spelled.fill(false);
            self.words += 1;
            // The generous prizes come once a game, or games would never end.
            let what = match self.words {
                2 => {
                    g.save = g.save.max(10.0);
                    "ball save"
                }
                5 => {
                    g.extra += 1;
                    "extra ball"
                }
                n if n % 2 == 1 => {
                    g.mult = (g.mult + 1).min(8);
                    "bonus x"
                }
                _ => {
                    g.pay(10_000);
                    "10,000"
                }
            };
            g.say(format!("{}: {what}", self.s.word));
            g.sfx.push(Sfx::Award);
        }
    }

    pub fn draw(&self, a: &mut Ascii) {
        for (p, e) in self.s.trail.iter().zip(&self.eaten) {
            if !e {
                a.put(*p, self.s.trail_ch, Dim);
            }
        }
        for (i, c) in self.s.word.bytes().enumerate() {
            a.put(self.s.letters[i], c, if self.spelled[i] { High } else { Mid });
        }
        for i in (0..DRIFTERS).filter(|&i| self.gone[i] == 0.0) {
            a.put(self.drifter(i), self.s.drift_ch, Mid);
        }
        a.text(self.s.tunnel.0, "[]", if self.tunnel_lit { Tint } else { Mid });
        for (i, (p, q)) in self.s.standups.iter().enumerate() {
            if self.lit[i] {
                a.line(*p, *q, High);
            }
        }
    }

    pub fn status(&self) -> Vec<(String, bool)> {
        let n = self.eaten.iter().filter(|e| **e).count();
        let word: String = self.s.word.chars().zip(&self.spelled).map(|(c, s)| if *s { c } else { '_' }).collect();
        vec![
            (format!("{} {n}/{}", self.s.trail_name, self.eaten.len()), n * 2 > self.eaten.len()),
            (format!("spell {word}"), self.spelled.iter().any(|s| *s)),
            (format!("{} {}/5", self.s.drift_name, self.caught % 5), self.caught % 5 > 2),
            (format!("{} {}", self.s.tunnel_name, if self.tunnel_lit { "lit" } else { "unlit" }), self.tunnel_lit),
        ]
    }

    /// Progress for the simulator: words, clears, catches.
    pub fn tally(&self) -> [u32; 3] {
        [self.words, self.clears, self.caught]
    }
}
