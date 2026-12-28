//! Coin-op: a fast fan of ramps, loops and combos in an old arcade.
use crate::ascii::{Ascii, Tone::*};
use crate::audio::{note, Voice, Wave::*};
use crate::physics::*;
use crate::kit::{row, stack, Spec};
use crate::table::*;

static META: Meta = Meta {
    key: "coin-op",
    name: "Coin-op",
    how: &[
        "ramps set up the next shot:",
        "chain them for combos.",
        "flippers shift 1up lanes.",
        "ramps and the scoop start",
        "missions. a target bank",
        "lights lock at the scoop.",
    ],
    tint: 0x9a93ab,
};
const LANE: u32 = 100;
const POP: u32 = 105;
const BANK: u32 = 110;
const RAMP: u32 = 120;
const SCOOP: u32 = 122;
const LOOP: u32 = 123;
const INVADER: u32 = 130;
const OUTLANE: u32 = 11;

const POPS: [V2; 3] = [v(215.0, 215.0), v(315.0, 215.0), v(265.0, 288.0)];
const HOLE: V2 = v(251.0, 408.0);
/// The left rail; the right one is its mirror image.
const RAIL: [V2; 7] = [
    v(142.0, 385.0),
    v(140.0, 340.0),
    v(122.0, 312.0),
    v(98.0, 312.0),
    v(82.0, 340.0),
    v(78.0, 420.0),
    v(78.0, 715.0),
];

#[derive(Default)]
pub struct CoinOp {
    lanes: [bool; 3],
    spelled: u32,
    banks: [Bank; 2],
    lock_lit: bool,
    locked: u32,
    kickback: bool,
    /// Balls riding a ramp: id, side, distance travelled.
    riding: Vec<(u32, usize, f32)>,
    hold: Holder,
    combo: u32,
    combo_t: f32,
    best_combo: u32,
    /// Ramps still owed before the super jackpot.
    jack: [bool; 2],
    invader: usize,
    spin: Spinner,
    ball: u32,
    claw: f32,
}

fn rail(side: usize, i: usize) -> V2 {
    if side == 0 { RAIL[i] } else { mir(RAIL[i]) }
}

/// Point at a distance along a rail, or `None` past its end.
fn along(side: usize, mut d: f32) -> Option<V2> {
    for i in 0..RAIL.len() - 1 {
        let (a, b) = (rail(side, i), rail(side, i + 1));
        let l = (b - a).len();
        if d < l {
            return Some(a.lerp(b, d / l));
        }
        d -= l;
    }
    None
}

impl CoinOp {
    fn chain(&mut self, g: &mut Core) {
        self.combo = if self.combo_t > 0.0 { self.combo + 1 } else { 1 };
        self.combo_t = 5.0;
        self.best_combo = self.best_combo.max(self.combo);
        g.pay(2_000 * self.combo.min(10) as u64);
        if self.combo > 1 {
            g.say(format!("combo {}", self.combo));
        }
    }

    fn claw_at(&self, g: &Core) -> V2 {
        v(251.0 + 150.0 * (g.t * 0.6).sin(), 572.0)
    }

    fn mystery(&mut self, g: &mut Core) {
        match (g.rnd() * 5.0) as u32 {
            0 if !self.kickback => {
                self.kickback = true;
                g.say("mystery: kickback");
            }
            1 if !self.lock_lit && !g.multi => {
                self.lock_lit = true;
                g.say("mystery: lock is lit");
            }
            2 => {
                g.mult = (g.mult + 1).min(8);
                g.say("mystery: bonus x");
            }
            3 => {
                g.save = g.save.max(12.0);
                g.say("mystery: ball save");
            }
            _ => {
                let n = 5_000 + (g.rnd() * 6.0) as u64 * 5_000;
                g.pay(n);
                g.say(format!("mystery: {}", commas(n)));
            }
        }
    }
}

impl Table for CoinOp {
    fn meta(&self) -> &'static Meta {
        &META
    }

    fn build(&mut self, g: &mut Core) {
        g.frame(Top::Arch, [Sling::Triangle; 2]);
        // Plunged balls stop here and fall to the lanes; left loops pass.
        g.add(Col::seg(v(190.0, 34.0), v(190.0, 78.0), 2.0).oneway(v(1.0, 0.0)).solid());
        for x in [205.0, 245.0, 285.0, 325.0] {
            g.wall(&[v(x, 112.0), v(x, 146.0)]);
        }
        for i in 0..3 {
            g.sensor(v(225.0 + 40.0 * i as f32, 130.0), 15.0, LANE + i);
        }
        for (i, p) in POPS.iter().enumerate() {
            g.add(Col::circ(*p, 24.0).kick(640.0).tag(POP + i as u32));
        }
        for (i, m) in [|p| p, mir as fn(V2) -> V2].into_iter().enumerate() {
            let q = |x, y| m(v(x, y));
            // Loop guide, then the ramp mouth with its sloping back wall.
            g.wall(&[q(66.0, 420.0), q(66.0, 255.0), q(92.0, 195.0)]);
            g.wall(&[q(102.0, 476.0), q(120.0, 420.0), q(122.0, 352.0), q(166.0, 366.0), q(166.0, 420.0), q(180.0, 466.0)]);
            g.sensor_dir(q(142.0, 392.0), 19.0, RAMP + i as u32, v(0.0, -1.0));
            g.sensor(q(44.0, 400.0), 18.0, LOOP + i as u32);
            let b: Vec<_> =
                (0..3).map(|k| 500.0 + k as f32 * 34.0).map(|y| (q(28.0, y), q(28.0, y + 26.0))).collect();
            self.banks[i] = Bank::new(g, BANK + 3 * i as u32, &b);
        }
        g.wall(&[v(214.0, 474.0), v(226.0, 432.0), v(226.0, 390.0), v(276.0, 378.0), v(276.0, 432.0), v(288.0, 474.0)]);
        g.sensor(HOLE, 20.0, SCOOP);
        self.invader = g.add(Col::circ(v(251.0, 520.0), 16.0).kick(320.0).tag(INVADER));
        g.w.cols[self.invader].on = false;
    }

    fn force(&self, b: &Ball, mode: Option<usize>) -> V2 {
        // Meteors: the table drifts in low gravity.
        v(0.0, if mode == Some(2) && b.p.x < 482.0 { -GRAVITY * 0.35 } else { 0.0 })
    }

    /// Lane change: each flip moves the lit letters along.
    fn flipped(&mut self, side: usize) {
        if side == 0 {
            self.lanes.rotate_left(1);
        } else {
            self.lanes.rotate_right(1);
        }
    }

    fn on_hit(&mut self, g: &mut Core, tag: u32, ball: u32, at: V2) {
        match tag {
            OUTLANE if self.kickback && at.x < 100.0 => {
                self.kickback = false;
                if let Some(b) = g.ball(ball) {
                    b.v = v(0.0, -1350.0);
                }
                g.say("kickback");
                g.sfx.push(Sfx::Save);
            }
            LANE..=102 => {
                let i = (tag - LANE) as usize;
                g.pay(500);
                g.sfx.push(Sfx::Lane);
                self.lanes[i] = true;
                if self.lanes.iter().all(|l| *l) {
                    self.lanes = [false; 3];
                    self.spelled += 1;
                    g.mult = (g.mult + 1).min(8);
                    g.pay(5_000);
                    g.sfx.push(Sfx::Award);
                    if self.spelled == 3 {
                        g.extra += 1;
                        g.say("1up: extra ball");
                    } else {
                        g.say(format!("1up: bonus x{}", g.mult));
                    }
                }
            }
            POP..=107 => {
                g.pay(300);
                g.sfx.push(Sfx::Bumper);
            }
            BANK..=115 => {
                for i in 0..2 {
                    if let Some(done) = self.banks[i].hit(g, tag) {
                        g.pay(750);
                        if done {
                            g.pay(5_000);
                            self.kickback = true;
                            self.lock_lit |= !g.multi;
                            g.say(if g.multi { "kickback lit" } else { "lock is lit" });
                        }
                    }
                }
            }
            RAMP | 121 => {
                let side = (tag - RAMP) as usize;
                // Too slow and it rolls back out.
                let Some(b) = g.ball(ball).filter(|b| b.v.y < -260.0 && !b.held) else { return };
                b.held = true;
                self.riding.push((ball, side, 0.0));
                g.sfx.push(Sfx::Launch);
                self.chain(g);
                if g.multi && !self.jack[side] {
                    self.jack[side] = true;
                    g.jackpot(20_000);
                    if self.jack == [true; 2] {
                        g.say("super jackpot at the scoop");
                    }
                }
            }
            SCOOP => {
                if g.multi {
                    if self.jack == [true; 2] {
                        self.jack = [false; 2];
                        g.jackpot(75_000);
                    }
                    self.hold.grab(g, ball, HOLE, 0.6);
                } else if self.lock_lit {
                    // Stays lit until multiball.
                    self.locked += 1;
                    self.lock_lit = self.locked < 3;
                    g.pay(5_000);
                    if self.locked == 3 {
                        self.locked = 0;
                        self.jack = [false; 2];
                        g.lock(ball, false);
                        for i in 0..3 {
                            let id = g.spawn(HOLE, v(0.0, 0.0));
                            self.hold.grab(g, id, HOLE, 0.8 + 0.6 * i as f32);
                        }
                        g.start_multi("multiball");
                    } else {
                        g.lock(ball, true);
                        g.say(format!("ball {} locked", self.locked));
                    }
                } else {
                    g.sfx.push(Sfx::Lock);
                    self.mystery(g);
                    self.hold.grab(g, ball, HOLE, 0.9);
                }
            }
            LOOP | 124 => {
                if tag == 124 {
                    self.spin.push(g, ball);
                }
                // Count a loop on the way up only.
                if g.ball(ball).is_some_and(|b| b.v.y < -150.0) {
                    self.chain(g);
                    g.sfx.push(Sfx::Lane);
                }
            }
            INVADER => {
                g.pay(1_500);
                g.sfx.push(Sfx::Target);
            }
            _ => {}
        }
    }

    fn update(&mut self, g: &mut Core, dt: f32) {
        if self.ball != g.ball_no {
            self.ball = g.ball_no;
            self.kickback = true;
        }
        // The claw takes a passing ball and drops it in the scoop.
        self.claw -= dt;
        let c = self.claw_at(g);
        if self.claw <= 0.0 {
            if let Some(b) = g.w.balls.iter_mut().find(|b| !b.held && (b.p - c).len() < 19.0) {
                b.p = HOLE + v(0.0, 24.0);
                b.v = v(0.0, -120.0);
                self.claw = 8.0;
                g.pay(2_500);
                g.say("the claw has you");
                g.sfx.push(Sfx::Award);
            }
        }
        self.combo_t = (self.combo_t - dt).max(0.0);
        g.score += self.spin.update(g, dt) * 250;
        for b in &mut self.banks {
            b.update(g, dt);
        }
        self.riding.retain_mut(|(id, side, d)| {
            *d += 620.0 * dt;
            let Some(b) = g.ball(*id) else { return false };
            match along(*side, *d) {
                Some(p) => b.p = p,
                None => {
                    b.held = false;
                    b.v = v(0.0, 260.0);
                    return false;
                }
            }
            true
        });
        for id in self.hold.due(g, dt) {
            let x = g.range(-90.0, 90.0);
            if let Some(b) = g.ball(id) {
                b.v = v(x, 260.0);
            }
        }
        // The invader marches across and creeps down while its mission runs.
        let on = g.mode_is(0);
        let left = g.mode.as_ref().map_or(0.0, |m| m.left);
        let c = &mut g.w.cols[self.invader];
        c.on = on;
        if on {
            let x = 251.0 + 130.0 * (left * 0.9).sin();
            c.shape = Shape::Circ(v(x, 500.0 + 120.0 * (1.0 - left / 40.0)));
        }
    }

    fn multi_end(&mut self, g: &mut Core) {
        self.jack = [false; 2];
        g.say("multiball over");
    }

    fn kit(&self) -> Spec {
        // A maze of dots between the ramps and the slings.
        let mut t = vec![];
        for (j, y) in [510.0, 547.0, 584.0, 621.0, 658.0].into_iter().enumerate() {
            for i in 0..13 {
                // Corridors: full rows, joined by columns.
                if j % 2 == 0 || i % 4 == 0 {
                    t.push(v(83.0 + i as f32 * 28.0, y));
                }
            }
        }
        let mut s = stack(28.0, 615.0, 2);
        s.extend(stack(474.0, 615.0, 2));
        Spec {
            word: "play",
            letters: row(v(170.0, 705.0), v(332.0, 705.0), 4),
            trail: t,
            trail_name: "dots",
            trail_ch: b'.',
            drift_name: "coins",
            drift_ch: b'$',
            drift: (v(251.0, 590.0), v(180.0, 80.0)),
            pegs: vec![v(150.0, 150.0), v(380.0, 150.0), v(140.0, 240.0), v(390.0, 240.0), v(170.0, 290.0), v(360.0, 290.0), v(205.0, 340.0), v(325.0, 340.0), v(265.0, 185.0), v(195.0, 560.0), v(251.0, 625.0), v(377.0, 640.0), v(412.0, 590.0), v(342.0, 600.0), v(251.0, 530.0), v(150.0, 205.0), v(380.0, 205.0)],
            rails: vec![(v(205.0, 655.0), v(225.0, 668.0))],
            standups: s,
            tunnel_name: "warp",
            tunnel: (v(112.0, 545.0), v(265.0, 165.0)),
            exit: v(30.0, 120.0),
        }
    }

    fn modes(&self) -> &'static [Mode; 4] {
        &[
            Mode { name: "invader", hint: "hit it before it lands", secs: 40.0, goal: 4, tags: &[INVADER] },
            Mode { name: "maze", hint: "lanes and loops", secs: 45.0, goal: 6, tags: &[100, 101, 102, 123, 124] },
            Mode { name: "meteors", hint: "pop bumpers, adrift", secs: 40.0, goal: 12, tags: &[105, 106, 107] },
            Mode { name: "racer", hint: "ramps, flat out", secs: 45.0, goal: 3, tags: &[120, 121] },
        ]
    }
    fn starts(&self) -> &'static [u32] {
        &[SCOOP, 120, 121]
    }
    fn finale(&self) -> &'static str {
        "kill screen"
    }
    fn skills(&self) -> &'static [u32] {
        &[100, 101, 102]
    }

    fn draw(&self, a: &mut Ascii, g: &Core) {
        // Rails, dotted; the way to the next combo is tinted.
        for side in 0..2 {
            let due = (g.multi && !self.jack[side]) || g.mode_is(3);
            let mut d = 0.0;
            while let Some(p) = along(side, d) {
                if p.y < 440.0 {
                    a.put(p, b'.', if due { Tint } else { Dim });
                }
                d += 19.0;
            }
            let mouth = if side == 0 { v(142.0, 430.0) } else { mir(v(142.0, 430.0)) };
            a.put(mouth, b'^', if due || self.combo_t > 0.0 { Tint } else { Mid });
        }
        for (i, s) in ["1", "u", "p"].iter().enumerate() {
            let aim = g.skill == Some(LANE + i as u32);
            let t = if aim { Tint } else if self.lanes[i] { High } else { Dim };
            a.text(v(225.0 + 40.0 * i as f32, 130.0), s, t);
        }
        let hot = self.lock_lit || (g.multi && self.jack == [true; 2]) || (g.mode.is_none() && !g.multi);
        a.text(HOLE, if self.lock_lit { "lock" } else { "?" }, if hot { Tint } else { Dim });
        for i in 0..self.locked {
            a.put(v(240.0 + 22.0 * i as f32, 360.0), b'o', Mid);
        }
        if self.kickback {
            a.put(v(38.0, 790.0), b'^', Mid);
        }
        if self.claw <= 0.0 {
            let c = self.claw_at(g);
            a.put(c - v(0.0, 20.0), b'|', Dim);
            a.text(c, "/^\\", Mid);
        }
        let ch = [b'-', b'\\', b'|', b'/'][(self.spin.a.abs() * 2.0) as usize % 4];
        a.put(v(458.0, 400.0), ch, Mid);
        if let (true, Shape::Circ(p)) = (g.mode_is(0), g.w.cols[self.invader].shape) {
            a.text(p, if (g.t * 3.0) as u32 % 2 == 0 { "/oo\\" } else { "\\oo/" }, Tint);
        }
    }

    fn sound(&self, s: Sfx) -> Vec<Voice> {
        // Square waves throughout, like a cabinet of the time.
        match s {
            Sfx::Bumper => vec![note(Square, 330.0, 0.08, 0.35).to(660.0), note(Noise, 2000.0, 0.04, 0.3)],
            Sfx::Sling => vec![note(Square, 220.0, 0.06, 0.35).to(110.0), note(Noise, 2600.0, 0.04, 0.35)],
            Sfx::Target => vec![note(Square, 880.0, 0.09, 0.3).to(220.0)],
            Sfx::Lane => arp(Square, &[988.0, 1319.0], 0.06, 0.12, 0.25),
            Sfx::Spin => vec![note(Square, 1400.0, 0.02, 0.18)],
            Sfx::Lock => arp(Square, &[262.0, 330.0, 392.0, 523.0], 0.05, 0.08, 0.28),
            Sfx::Award => arp(Square, &[523.0, 659.0, 784.0, 1047.0, 784.0, 1047.0], 0.07, 0.1, 0.28),
            Sfx::Jackpot => {
                arp(Square, &[523.0, 784.0, 1047.0, 523.0, 784.0, 1047.0, 1319.0, 1568.0], 0.055, 0.12, 0.3)
            }
            Sfx::Multi => {
                let mut o = arp(Square, &[196.0, 262.0, 330.0, 392.0, 523.0, 659.0, 784.0, 1047.0], 0.09, 0.14, 0.3);
                o.push(note(Tri, 98.0, 0.9, 0.5).to(196.0));
                o
            }
            Sfx::Drain => arp(Square, &[494.0, 440.0, 392.0, 330.0, 262.0, 196.0], 0.08, 0.1, 0.28),
            Sfx::Save => arp(Square, &[392.0, 523.0, 784.0], 0.06, 0.1, 0.28),
            Sfx::Over => arp(Square, &[392.0, 370.0, 349.0, 330.0, 196.0], 0.18, 0.24, 0.3),
            _ => cabinet(s),
        }
    }

    fn status(&self, g: &Core) -> Vec<(String, bool)> {
        let mut o = vec![
            (format!("Combo {} (best {})", if self.combo_t > 0.0 { self.combo } else { 0 }, self.best_combo), self.combo_t > 0.0),
            (format!("1up spelled {}/3", self.spelled.min(3)), self.spelled > 0),
            ("Kickback, left side".into(), self.kickback),
            (format!("Balls locked {}/3", self.locked), self.lock_lit),
        ];
        if g.multi {
            let sup = self.jack == [true; 2];
            o.push((if sup { "Super: scoop" } else { "Jackpots: both ramps" }.into(), true));
        }
        o
    }
}
