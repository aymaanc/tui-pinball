//! Low Water: a rock pool whose tide changes the physics as it rises and falls.
use crate::audio::{note, Voice, Wave::*};
use crate::physics::*;
use crate::ascii::{Ascii, Tone::*};
use crate::kit::{row, stack, Spec};
use crate::table::*;
use std::f32::consts::TAU;

static META: Meta = Meta {
    key: "low-water",
    name: "Low Water",
    how: &[
        "under water the ball floats.",
        "catch creatures wet or dry.",
        "finds and barnacles light",
        "the pool; lock three there.",
        "the channel starts a mode.",
    ],
    tint: 0x7f9da3,
};
const PERIOD: f32 = 30.0;
const ANEM: [(V2, f32); 3] = [(v(95.0, 525.0), 24.0), (v(168.0, 455.0), 24.0), (v(82.0, 420.0), 20.0)];
const POOL: V2 = v(110.0, 262.0);
/// Name, position, and whether it shows itself under water.
const LIFE: [(&str, V2, bool); 5] = [
    ("Crab", v(205.0, 150.0), false),
    ("Limpet", v(405.0, 270.0), false),
    ("Octopus", v(205.0, 355.0), true),
    ("Fish", v(385.0, 520.0), true),
    ("Urchin", v(251.0, 600.0), false),
];
const ANEMONE: u32 = 100;
const BARN: u32 = 110;
const STAR: u32 = 120;
const CREATURE: u32 = 130;
const CHANNEL: u32 = 140;
const LOCK: u32 = 141;
const POOLSPIN: V2 = v(190.0, 612.0);

#[derive(Default)]
pub struct LowWater {
    clock: f32,
    line: f32,
    barn: Bank,
    star: Spinner,
    got: [bool; 5],
    lit: bool,
    pools: u32,
    hold: Holder,
    surf: f32,
    fish: usize,
    swim: V2,
    /// The whirlpool turns for half of each cycle.
    whirl: bool,
    whirled: f32,
    was_wet: u64,
}

impl LowWater {
    /// 0 at low water, 1 at high.
    fn height(&self) -> f32 {
        0.5 - 0.5 * (self.clock * TAU / PERIOD).cos()
    }
    fn ready(&self, i: usize) -> bool {
        !self.got[i] && ((if i == 3 { self.swim.y } else { LIFE[i].1.y }) > self.line) == LIFE[i].2
    }
    fn collect(&mut self, g: &mut Core, i: usize) {
        self.got[i] = true;
        self.lit |= !g.multi;
        g.pay(5_000);
        g.say(format!("{} FOUND", LIFE[i].0.to_uppercase()));
        g.sfx.push(Sfx::Award);
        if self.got.iter().all(|x| *x) {
            self.got = [false; 5];
            g.mult = (g.mult + 2).min(8);
            g.pay(50_000);
            g.say("POOL COMPLETE");
        }
    }
}

impl Table for LowWater {
    fn meta(&self) -> &'static Meta {
        &META
    }

    fn build(&mut self, g: &mut Core) {
        self.line = 624.0;
        g.frame(Top::Arch, [Sling::Triangle, Sling::Round(23.0)]);
        g.wall(&[v(21.0, 218.0), v(74.0, 268.0), v(110.0, 284.0), v(146.0, 268.0), v(158.0, 235.0)]);
        let ch = [v(285.0, 420.0), v(262.0, 350.0), v(292.0, 280.0), v(270.0, 215.0)];
        g.wall(&ch);
        g.wall(&ch.map(|p| p + v(46.0, 0.0)));
        g.wall(&[v(20.0, 600.0), v(44.0, 630.0), v(20.0, 665.0)]);
        g.add(Col::circ(v(392.0, 420.0), 13.0).solid());
        g.add(Col::circ(v(425.0, 350.0), 9.0).solid());
        for (i, (p, r)) in ANEM.iter().enumerate() {
            g.add(Col::circ(*p, *r).kick(620.0).tag(ANEMONE + i as u32));
        }
        let b: Vec<_> = (0..5).map(|i| i as f32 * 35.0 + 395.0).map(|y| (v(473.0, y), v(473.0, y + 27.0))).collect();
        self.barn = Bank::new(g, BARN, &b);
        // Reaches across to the anemones and the pool.
        g.w.upper(v(472.0, 610.0), -1.0, 46.0);
        self.fish = g.w.sensors.len() + 3;
        self.swim = LIFE[3].1;
        for (i, l) in LIFE.iter().enumerate() {
            g.sensor(l.1, 26.0, CREATURE + i as u32);
        }
        g.sensor(v(310.0, 480.0), 20.0, STAR);
        g.sensor(v(300.0, 315.0), 18.0, CHANNEL);
        g.sensor(POOL, 17.0, LOCK);
    }

    fn force(&self, b: &Ball, mode: Option<usize>) -> V2 {
        // Storm surge throws everything about; moonlight lifts it.
        let extra = match mode {
            Some(0) if b.p.x < 482.0 => v((self.clock * 2.6).sin() * 420.0, 0.0),
            Some(1) if b.p.x < 482.0 => v(0.0, -GRAVITY * 0.28),
            _ => v(0.0, 0.0),
        };
        let d = b.p - POOLSPIN;
        let r = d.len();
        let extra = if self.whirl && r < 72.0 {
            // Round and gently in; the spin soon flings the ball out.
            extra + d.unit().perp() * 1500.0 - d.unit() * 700.0
        } else {
            extra
        };
        if b.p.y < self.line || b.p.x > 482.0 {
            return extra;
        }
        // Buoyancy, drag and a slow swaying current.
        let sway = (self.clock * 0.9 + b.p.y * 0.012).sin() * 70.0;
        let lift = if mode == Some(1) { 0.12 } else { 0.21 };
        extra + v(sway - b.v.x * 0.55, -GRAVITY * lift - b.v.y * 0.55)
    }

    fn on_hit(&mut self, g: &mut Core, tag: u32, ball: u32, at: V2) {
        match tag {
            ANEMONE..=102 => {
                let wet = at.y > self.line;
                g.pay(if wet { 400 } else { 200 });
                g.sfx.push(Sfx::Bumper);
            }
            BARN..=114 => {
                if let Some(done) = self.barn.hit(g, tag) {
                    g.pay(750);
                    if !g.multi {
                        self.lit = true;
                        g.say("POOL IS LIT");
                    }
                    if done {
                        g.pay(10_000);
                        g.mult = (g.mult + 1).min(8);
                    }
                }
            }
            STAR => self.star.push(g, ball),
            CREATURE..=134 => {
                let i = (tag - CREATURE) as usize;
                if self.ready(i) {
                    self.collect(g, i);
                }
            }
            CHANNEL => {
                g.pay(1_500);
                g.sfx.push(Sfx::Lane);
            }
            LOCK => {
                if g.multi {
                    // Worth most on the crest of the tide.
                    let n = 10_000 + (self.height() * 40.0) as u64 * 1_000;
                    g.jackpot(n);
                    self.hold.grab(g, ball, POOL, 0.5);
                } else if self.lit {
                    self.lit = false;
                    self.pools += 1;
                    g.pay(5_000);
                    if self.pools == 3 {
                        self.pools = 0;
                        g.lock(ball, false);
                        for i in 0..3 {
                            let x = g.range(120.0, 300.0);
                            g.spawn(POOL + v(i as f32 * 20.0 - 20.0, -45.0), v(x, -260.0 - 90.0 * i as f32));
                        }
                        g.start_multi("SPRING TIDE");
                    } else {
                        g.lock(ball, true);
                        g.say(format!("POOL {} OF 3", self.pools));
                    }
                } else {
                    g.pay(1_000);
                    self.hold.grab(g, ball, POOL, 0.5);
                }
            }
            _ => {}
        }
    }

    fn update(&mut self, g: &mut Core, dt: f32) {
        // The shoal holds the tide in; barnacle hour holds it out.
        let level = self.height();
        let held = (g.mode_is(3) && level > 0.8) || (g.mode_is(2) && level < 0.2);
        if !held {
            self.clock += dt * if g.mode_is(3) || g.mode_is(2) { 2.5 } else { 1.0 };
        }
        self.whirl = (g.t / 8.0) as u32 % 2 == 1;
        if self.whirl && g.w.balls.iter().any(|b| (b.p - POOLSPIN).len() < 60.0) {
            self.whirled += dt;
            if self.whirled > 0.5 {
                self.whirled = 0.0;
                g.pay(1_000);
                g.sfx.push(Sfx::Spin);
            }
        }
        // The fish never keeps still.
        let q = g.t * if g.mode_is(3) { 1.5 } else { 0.7 };
        self.swim = v(365.0 + 62.0 * q.sin(), 535.0 + 22.0 * (q * 1.7).cos());
        g.w.sensors[self.fish].c = self.swim;
        self.line = 624.0 - 432.0 * self.height();
        g.score += self.star.update(g, dt) * 200;
        self.barn.update(g, dt);
        for id in self.hold.due(g, dt) {
            let (x, y) = (g.range(140.0, 330.0), g.range(-560.0, -430.0));
            if let Some(b) = g.ball(id) {
                b.v = v(x, y);
            }
        }
        // Splash on crossing the surface.
        let mut wet = 0;
        for i in 0..g.w.balls.len() {
            let (p, vel, id) = (g.w.balls[i].p, g.w.balls[i].v, g.w.balls[i].id);
            let bit = 1 << (id % 64);
            let under = p.y > self.line && p.x < 482.0;
            if under {
                wet |= bit;
            }
            if under != (self.was_wet & bit != 0) && vel.y.abs() > 120.0 && p.x < 482.0 {
                g.voices.push(note(Noise, 1400.0, 0.16, 0.3).to(500.0));
            }
        }
        self.was_wet = wet;
        self.surf -= dt;
        if self.surf <= 0.0 {
            self.surf = 6.0;
            g.voices.push(note(Noise, 420.0, 5.5, 0.16).to(260.0).swell(0.45));
        }
    }

    fn multi_end(&mut self, g: &mut Core) {
        g.say("THE TIDE EBBS");
    }

    fn kit(&self) -> Spec {
        // Shells along two tidelines and under the arch.
        let wave = |x: f32, y: f32| v(x, y + (x * 0.05).sin() * 9.0);
        let mut t: Vec<V2> = (0..12).map(|i| wave(120.0 + i as f32 * 24.0, 705.0)).collect();
        t.extend((0..11).map(|i| wave(130.0 + i as f32 * 25.0, 560.0)));
        t.extend((0..9).map(|i| polar(v(270.0, 270.0), 205.0, 3.9 + i as f32 * 0.19)));
        Spec {
            word: "tide",
            letters: row(v(170.0, 662.0), v(332.0, 662.0), 4),
            trail: t,
            trail_name: "shells",
            trail_ch: b',',
            drift_name: "bubbles",
            drift_ch: b'o',
            drift: (v(250.0, 560.0), v(170.0, 90.0)),
            pegs: vec![v(365.0, 600.0), v(425.0, 565.0), v(240.0, 290.0), v(365.0, 195.0), v(345.0, 125.0), v(405.0, 180.0), v(165.0, 350.0), v(255.0, 85.0), v(130.0, 160.0), v(420.0, 455.0), v(225.0, 415.0)],
            rails: vec![(v(110.0, 655.0), v(135.0, 670.0)), (v(375.0, 330.0), v(400.0, 318.0))],
            standups: stack(28.0, 305.0, 3),
            tunnel_name: "cave",
            tunnel: (v(43.0, 575.0), v(445.0, 300.0)),
            exit: v(-90.0, 160.0),
        }
    }

    fn modes(&self) -> &'static [Mode; 4] {
        &[
            Mode { name: "storm surge", hint: "anemones in the swell", secs: 40.0, goal: 7, tags: &[100, 101, 102] },
            Mode { name: "moonlight", hint: "touch any creature", secs: 40.0, goal: 4, tags: &[130, 131, 132, 133, 134] },
            Mode { name: "barnacle hour", hint: "low tide: the right wall", secs: 40.0, goal: 3, tags: &[110, 111, 112, 113, 114] },
            Mode { name: "shoal", hint: "starfish and fish", secs: 40.0, goal: 3, tags: &[120, 133] },
        ]
    }
    fn starts(&self) -> &'static [u32] {
        &[140]
    }
    fn finale(&self) -> &'static str {
        "king tide"
    }
    fn skills(&self) -> &'static [u32] {
        &[130, 131, 141]
    }

    fn draw(&self, a: &mut Ascii, g: &Core) {
        // The waterline: a sparse row of ripples.
        for i in 0..19 {
            let x = 28.0 + ((i * 24) as f32 + g.t * 14.0) % 452.0;
            a.put(v(x, self.line + (x * 0.03 + g.t).sin() * 5.0), b'~', Dim);
        }
        let star = [b'*', b'x', b'+'][(self.star.a.abs() * 2.0) as usize % 3];
        a.put(v(310.0, 480.0), star, Mid);
        for (i, l) in LIFE.iter().enumerate() {
            let p = if i == 3 { self.swim } else { l.1 };
            let art = ["v.v", "/_\\", "nnn", "><>", "***"][i];
            a.text(p, art, if self.ready(i) { Tint } else { Dim });
        }
        for k in 0..6 {
            let u = k as f32 * 1.05 + if self.whirl { g.t * 5.0 } else { 0.0 };
            let q = polar(POOLSPIN, 22.0 + 7.0 * (k % 3) as f32 * 1.6, u);
            a.put(q, if self.whirl { b'~' } else { b'.' }, if self.whirl { Mid } else { Dim });
        }
        for i in 0..self.pools {
            a.text(POOL + v(i as f32 * 26.0 - 13.0, 4.0), "()", Mid);
        }
        if self.lit || g.multi {
            a.text(POOL - v(0.0, 34.0), "v", Tint);
        }
    }

    fn sound(&self, s: Sfx) -> Vec<Voice> {
        let bloop = |f: f32, d: f32| note(Sine, f, d, 0.5).to(f * 2.1);
        match s {
            Sfx::Bumper => vec![bloop(260.0, 0.13), note(Noise, 900.0, 0.06, 0.3)],
            Sfx::Sling => vec![bloop(150.0, 0.1), note(Noise, 1600.0, 0.05, 0.4)],
            Sfx::Target => vec![note(Noise, 2800.0, 0.03, 0.5), bloop(520.0, 0.07)],
            Sfx::Lane => vec![bloop(420.0, 0.12), bloop(560.0, 0.12).at(0.09)],
            Sfx::Spin => vec![note(Sine, 900.0, 0.04, 0.2).to(1300.0)],
            Sfx::Lock => vec![note(Sine, 420.0, 0.5, 0.5).to(110.0), note(Noise, 700.0, 0.5, 0.4).to(200.0)],
            Sfx::Award => arp(Sine, &[440.0, 554.0, 659.0, 880.0], 0.08, 0.3, 0.4),
            Sfx::Jackpot => {
                let mut o = arp(Sine, &[523.0, 659.0, 784.0, 1047.0, 1319.0], 0.07, 0.4, 0.4);
                o.push(note(Noise, 600.0, 0.9, 0.5).to(2500.0).swell(0.3));
                o
            }
            Sfx::Multi => {
                let mut o = arp(Sine, &[262.0, 330.0, 392.0, 523.0, 659.0, 784.0], 0.12, 0.6, 0.35);
                o.push(note(Noise, 250.0, 2.2, 0.7).to(2200.0).swell(0.6));
                o
            }
            Sfx::Drain => vec![note(Sine, 330.0, 0.8, 0.5).to(70.0), note(Noise, 900.0, 0.7, 0.35).to(150.0)],
            Sfx::Save => vec![bloop(330.0, 0.15), bloop(440.0, 0.2).at(0.12)],
            Sfx::Over => arp(Sine, &[440.0, 370.0, 294.0, 220.0], 0.25, 0.6, 0.4),
            _ => cabinet(s),
        }
    }

    fn status(&self, _g: &Core) -> Vec<(String, bool)> {
        let rising = (self.clock / PERIOD).fract() < 0.5;
        let mut o = vec![(
            format!("Tide {:>3.0}% {}", self.height() * 100.0, if rising { "rising" } else { "falling" }),
            false,
        )];
        for (i, l) in LIFE.iter().enumerate() {
            o.push((format!("{} ({})", l.0, if l.2 { "wet" } else { "dry" }), self.got[i]));
        }
        o.push((format!("Balls in pool: {}/3", self.pools), self.lit));
        o
    }
}
