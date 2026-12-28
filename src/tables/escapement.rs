//! Escapement: time shots through the gaps in a turning ring at a watch's heart.
use crate::audio::{note, Voice, Wave::*};
use crate::physics::*;
use crate::ascii::{Ascii, Tone::*};
use crate::kit::{row, stack, Spec, TOY};
use crate::table::*;
use std::f32::consts::{PI, TAU};

static META: Meta = Meta {
    key: "escapement",
    name: "Escapement",
    how: &[
        "roll over all twelve hours.",
        "shoot through a gap in the",
        "turning ring to lock a ball;",
        "three make a multiball.",
        "the pendulum starts a mode.",
    ],
    tint: 0xa39a80,
};
const C: V2 = v(251.0, 330.0);
const RING: f32 = 112.0;
const GAP: f32 = 0.64;
const SEGS: usize = 8;
const COGS: [V2; 2] = [v(112.0, 585.0), v(390.0, 585.0)];
const HOUR: u32 = 100;
const WHEEL: u32 = 120;
const BOB: u32 = 121;
const COG: u32 = 122;
const SLOW: u32 = 130;
const FAST: u32 = 140;

#[derive(Default)]
pub struct Escapement {
    first: usize,
    ang: f32,
    speed: f32,
    goal: f32,
    hours: [bool; 12],
    pockets: u32,
    slow: Bank,
    fast: Bank,
    bob: usize,
    cuckoo: usize,
    out: f32,
    swing: f32,
    hold: Holder,
    clock: f32,
    tick: i32,
}

const PIVOT: V2 = v(251.0, 505.0);

fn hour_at(i: usize) -> V2 {
    polar(C, 160.0, i as f32 * TAU / 12.0 - PI / 2.0)
}

impl Escapement {
    /// Closeness of the hand to twelve, 0..1.
    fn noon(&self) -> f32 {
        0.5 + 0.5 * (self.clock * TAU / 12.0).cos()
    }
    fn place(&self, g: &mut Core) {
        for a in 0..3 {
            let start = self.ang + a as f32 * TAU / 3.0 + GAP * 0.5;
            let step = (TAU / 3.0 - GAP) / SEGS as f32;
            for k in 0..SEGS {
                let c = &mut g.w.cols[self.first + a * SEGS + k];
                let t = start + k as f32 * step;
                c.shape = Shape::Seg(polar(C, RING, t), polar(C, RING, t + step));
                c.spin = Some((C, self.speed));
            }
        }
    }
    /// Velocity that carries a ball from the hub through the lowest gap.
    fn exit(&self) -> V2 {
        const SPEED: f32 = 760.0;
        let lead = self.speed * (RING / SPEED);
        let a = (0..3)
            .map(|k| self.ang + k as f32 * TAU / 3.0 + lead)
            .max_by(|a, b| a.sin().total_cmp(&b.sin()))
            .unwrap();
        polar(v(0.0, 0.0), SPEED, a)
    }
}

impl Table for Escapement {
    fn meta(&self) -> &'static Meta {
        &META
    }

    fn build(&mut self, g: &mut Core) {
        g.frame(Top::Arch, [Sling::Round(25.0); 2]);
        self.speed = 0.5;
        self.goal = 0.5;
        self.first = g.w.cols.len();
        for _ in 0..3 * SEGS {
            g.add(Col::seg(C, C, 4.0).rest(0.5));
        }
        self.place(g);
        for i in 0..12 {
            g.sensor(hour_at(i), 27.0, HOUR + i as u32);
        }
        g.sensor(C, 66.0, WHEEL);
        // Rim cogs nudge the ball along the case.
        for y in [300.0, 360.0, 420.0] {
            for (x, w) in [(24.0, 9.0), (478.0, -9.0)] {
                let mut c = Col::circ(v(x, y), 13.0).kick(330.0).tag(TOY + 1);
                c.spin = Some((v(x, y), w));
                g.add(c);
            }
        }
        self.cuckoo = g.add(Col::circ(v(476.0, 235.0), 14.0).kick(420.0).tag(TOY));
        self.bob = g.add(Col::circ(v(251.0, 600.0), 15.0).kick(420.0).tag(BOB));
        for (i, p) in COGS.iter().enumerate() {
            let mut c = Col::circ(*p, 24.0).kick(600.0).tag(COG + i as u32);
            c.spin = Some((*p, if i == 0 { 6.0 } else { -6.0 }));
            g.add(c);
        }
        let b = |x: f32| -> Vec<(V2, V2)> {
            (0..2).map(|i| 475.0 + i as f32 * 36.0).map(|y| (v(x, y), v(x, y + 28.0))).collect()
        };
        self.slow = Bank::new(g, SLOW, &b(28.0));
        self.fast = Bank::new(g, FAST, &b(474.0));
        // The crown: stops a full plunge above the twelve.
        g.add(Col::circ(v(222.0, 46.0), 9.0).solid());
    }

    fn substep(&mut self, g: &mut Core, dt: f32) {
        let goal = match g.mode.as_ref().map(|m| m.id) {
            Some(0) => 1.7 * self.goal.signum(),
            Some(1) => 0.0,
            Some(2) => -1.0,
            _ => self.goal,
        };
        self.speed += (goal - self.speed) * (dt * 1.5).min(1.0);
        self.ang += self.speed * dt;
        // The pendulum guards the middle; an alarm makes it frantic.
        self.swing += dt * if g.mode_is(3) { 5.0 } else { 2.2 };
        let a = 0.75 * self.swing.sin();
        g.w.cols[self.bob].shape = Shape::Circ(PIVOT + v(a.sin(), a.cos()) * 92.0);
        self.place(g);
    }

    fn on_hit(&mut self, g: &mut Core, tag: u32, ball: u32, _at: V2) {
        match tag {
            HOUR..=111 => {
                let i = (tag - HOUR) as usize;
                if !self.hours[i] {
                    self.hours[i] = true;
                    g.pay(1_000);
                    g.sfx.push(Sfx::Lane);
                    if self.hours.iter().all(|h| *h) {
                        self.hours = [false; 12];
                        g.mult = (g.mult + 1).min(8);
                        g.pay(60_000);
                        g.say("FULLY WOUND");
                        g.sfx.push(Sfx::Award);
                    }
                } else {
                    g.pay(100);
                }
            }
            WHEEL => {
                if g.multi {
                    let n = 10_000 + (self.noon() * 50.0) as u64 * 1_000;
                    g.jackpot(n);
                    self.hold.grab(g, ball, C, 0.5);
                } else {
                    self.pockets += 1;
                    g.pay(5_000);
                    if self.pockets == 3 {
                        g.lock(ball, false);
                        // Let them go one after another so they do not collide.
                        for i in 0..3 {
                            let id = g.spawn(C, v(0.0, 0.0));
                            self.hold.grab(g, id, C, 0.8 + 0.7 * i as f32);
                        }
                        self.pockets = 0;
                        g.start_multi("CHIME");
                    } else {
                        g.lock(ball, true);
                        g.say(format!("POCKET {} OF 3", self.pockets));
                    }
                }
            }
            TOY => {
                // Only counts while the bird is out.
                if self.out > 0.5 {
                    g.pay(5_000);
                    g.say("cuckoo");
                    for (i, f) in [784.0, 622.0].into_iter().enumerate() {
                        g.voices.push(note(Sine, f, 0.25, 0.4).at(0.28 * i as f32));
                    }
                }
            }
            161 => g.pay(200),
            BOB => {
                g.pay(500);
                g.sfx.push(Sfx::Lane);
            }
            COG | 123 => {
                g.pay(300);
                g.sfx.push(Sfx::Bumper);
            }
            _ => {
                let s = self.slow.hit(g, tag);
                let f = self.fast.hit(g, tag);
                if s.is_some() || f.is_some() {
                    g.pay(1_000);
                    let dir = self.goal.signum();
                    if s.is_some() {
                        self.goal = dir * (self.goal.abs() - 0.15).max(0.25);
                    } else {
                        self.goal = dir * (self.goal.abs() + 0.2).min(1.3);
                    }
                    if s == Some(true) || f == Some(true) {
                        self.goal = -self.goal;
                        g.pay(5_000);
                        g.say("MOVEMENT REVERSED");
                    }
                }
            }
        }
    }

    fn update(&mut self, g: &mut Core, dt: f32) {
        self.clock += dt;
        self.slow.update(g, dt);
        self.fast.update(g, dt);
        for id in self.hold.due(g, dt) {
            let e = self.exit();
            if let Some(b) = g.ball(id) {
                b.v = e;
            }
        }
        // The cuckoo looks out for four seconds in every ten.
        let goal = if self.clock % 10.0 < 4.0 { 1.0 } else { 0.0 };
        self.out += (goal - self.out) * (dt * 5.0).min(1.0);
        let c = &mut g.w.cols[self.cuckoo];
        c.shape = Shape::Circ(v(478.0 - 42.0 * self.out, 235.0));
        c.on = self.out > 0.1;
        let t = (self.clock * 2.0) as i32;
        if t != self.tick {
            self.tick = t;
            let f = if t % 2 == 0 { 2300.0 } else { 1750.0 };
            g.voices.push(note(Fm(1.41, 2.0), f, 0.025, 0.12));
        }
    }

    fn multi_end(&mut self, g: &mut Core) {
        g.say("RUN DOWN");
    }

    fn kit(&self) -> Spec {
        // Pinions trace the case below the dial, and the back plate.
        let mut t: Vec<V2> = (0..15).map(|i| polar(C, 212.0, 0.62 + i as f32 * 0.136)).collect();
        t.extend(row(v(130.0, 712.0), v(372.0, 712.0), 11));
        t.extend((0..9).map(|i| polar(C, 212.0, 3.75 + i as f32 * 0.22)));
        let mut s = stack(28.0, 560.0, 2);
        s.extend(stack(474.0, 560.0, 2));
        Spec {
            word: "wind",
            letters: row(v(170.0, 668.0), v(332.0, 668.0), 4),
            trail: t,
            trail_name: "pinions",
            trail_ch: b'.',
            drift_name: "jewels",
            drift_ch: b'*',
            drift: (v(251.0, 590.0), v(180.0, 90.0)),
            pegs: (0..12).map(|i| polar(C, 192.0, (i as f32 + 0.5) * TAU / 12.0)).collect(),
            rails: vec![(v(195.0, 630.0), v(170.0, 645.0)), (v(307.0, 630.0), v(332.0, 645.0)), (v(150.0, 520.0), v(175.0, 530.0)), (v(352.0, 520.0), v(327.0, 530.0)), (v(80.0, 440.0), v(95.0, 455.0)), (v(422.0, 440.0), v(407.0, 455.0))],
            standups: s,
            tunnel_name: "hatch",
            tunnel: (v(44.0, 655.0), v(262.0, 95.0)),
            exit: v(0.0, 60.0),
        }
    }

    fn modes(&self) -> &'static [Mode; 4] {
        &[
            Mode { name: "overwound", hint: "any hour, fast ring", secs: 40.0, goal: 8, tags: &[100, 101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 111] },
            Mode { name: "stopped clock", hint: "free it: hit the cogs", secs: 40.0, goal: 6, tags: &[122, 123] },
            Mode { name: "rewind", hint: "hours seven to eleven", secs: 45.0, goal: 4, tags: &[107, 108, 109, 110, 111] },
            Mode { name: "alarm", hint: "side targets", secs: 40.0, goal: 3, tags: &[130, 131, 140, 141] },
        ]
    }
    fn starts(&self) -> &'static [u32] {
        &[121]
    }
    fn finale(&self) -> &'static str {
        "midnight"
    }
    fn skills(&self) -> &'static [u32] {
        &[100, 101, 111]
    }

    fn draw(&self, a: &mut Ascii, g: &Core) {
        const NUM: [&str; 12] = ["12", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11"];
        let want = g.mode.as_ref().map_or(&[][..], |m| self.modes()[m.id].tags);
        for (i, n) in NUM.iter().enumerate() {
            let aim = want.contains(&(HOUR + i as u32)) || g.skill == Some(HOUR + i as u32);
            a.text(hour_at(i), n, if aim { Tint } else if self.hours[i] { High } else { Dim });
        }
        let h = self.clock * TAU / 12.0 - PI / 2.0;
        a.line(C, polar(C, 78.0, h), if g.multi && self.noon() > 0.8 { Tint } else { Dim });
        a.put(C, b'o', Mid);
        for i in 0..self.pockets {
            a.text(polar(C, 80.0, self.ang + PI / 3.0 + i as f32 * TAU / 3.0), "()", Mid);
        }
        if let Shape::Circ(p) = g.w.cols[self.bob].shape {
            a.line(PIVOT, p - (p - PIVOT) * 0.2, Dim);
        }
        if self.out > 0.5 {
            a.text(v(478.0 - 42.0 * self.out, 235.0), "<o)=", Tint);
        }
        for (i, p) in COGS.iter().enumerate() {
            a.put(*p, [b'+', b'x'][((g.t * 4.0) as usize + i) % 2], Dim);
        }
    }

    fn sound(&self, s: Sfx) -> Vec<Voice> {
        let bell = |f: f32, d: f32, vol: f32| note(Fm(1.41, 3.5), f, d, vol);
        match s {
            Sfx::Bumper => vec![bell(620.0, 0.25, 0.35), note(Noise, 3000.0, 0.03, 0.3)],
            Sfx::Sling => (0..3).map(|i| note(Noise, 3800.0, 0.02, 0.45).at(i as f32 * 0.03)).collect(),
            Sfx::Target => vec![note(Fm(2.7, 2.0), 1200.0, 0.08, 0.35), note(Noise, 4500.0, 0.02, 0.4)],
            Sfx::Lane => vec![bell(1175.0, 0.4, 0.25)],
            Sfx::Spin => vec![note(Noise, 5000.0, 0.012, 0.4)],
            Sfx::Lock => {
                let mut o: Vec<Voice> = (0..6).map(|i| note(Noise, 3000.0, 0.02, 0.45).at(i as f32 * 0.05)).collect();
                o.push(bell(440.0, 1.0, 0.4).at(0.3));
                o
            }
            Sfx::Award => arp(Fm(1.41, 3.0), &[587.0, 740.0, 880.0, 1175.0], 0.1, 0.7, 0.3),
            Sfx::Jackpot => vec![bell(294.0, 1.8, 0.5), bell(587.0, 1.4, 0.35), bell(880.0, 1.2, 0.25).at(0.12)],
            // The Westminster quarter.
            Sfx::Multi => arp(Fm(1.41, 3.0), &[659.0, 523.0, 587.0, 392.0, 392.0, 587.0, 659.0, 523.0], 0.24, 1.0, 0.35),
            Sfx::Drain => (0..9).map(|i| note(Fm(1.41, 2.0), 900.0 - i as f32 * 80.0, 0.06, 0.35).at(i as f32 * (0.05 + i as f32 * 0.008))).collect(),
            Sfx::Save => arp(Fm(1.41, 2.0), &[740.0, 988.0], 0.12, 0.4, 0.35),
            Sfx::Over => arp(Fm(1.41, 3.5), &[196.0, 196.0, 196.0], 0.7, 1.4, 0.45),
            _ => cabinet(s),
        }
    }

    fn status(&self, g: &Core) -> Vec<(String, bool)> {
        let n = self.hours.iter().filter(|h| **h).count();
        let mut o = vec![
            (format!("Hours lit: {n}/12"), n >= 9),
            (format!("Pockets filled: {}/3", self.pockets), self.pockets > 0),
            (format!("Ring speed: {:.2} {}", self.goal.abs(), if self.goal > 0.0 { "cw" } else { "ccw" }), false),
            ("Left targets: slower".into(), false),
            ("Right targets: faster".into(), false),
        ];
        if g.multi {
            o.push((format!("Jackpot {},000", 10 + (self.noon() * 50.0) as u32), true));
        }
        o
    }
}
