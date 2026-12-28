//! Signal Box: set three switch points to deliver trains to the ticketed station.
use crate::audio::{note, Voice, Wave::*};
use crate::physics::*;
use crate::ascii::{Ascii, Tone::*};
use crate::kit::{row, stack, Spec, TOY};
use crate::table::*;

static META: Meta = Meta {
    key: "signal-box",
    name: "Signal Box",
    how: &[
        "shoot a side lane to reach",
        "the junction. s sets the",
        "route. deliver to the ticket",
        "station to park a train;",
        "the shunter starts a mode.",
    ],
    tint: 0xa08585,
};
const NAMES: [&str; 3] = ["ASH", "BAY", "COG"];
const STN: [V2; 3] = [v(91.0, 422.0), v(251.0, 437.0), v(411.0, 422.0)];
const POINTS: [V2; 3] = [v(251.0, 232.0), v(141.0, 350.0), v(361.0, 350.0)];
const STATION: u32 = 100;
const SIGNAL: u32 = 110;
const BUFFER: u32 = 120;
const TABLE: u32 = 121;
const ORBIT: u32 = 122;
const POINT: u32 = 130;
const SHUNTER: u32 = 140;

#[derive(Default)]
pub struct SignalBox {
    blades: [usize; 3],
    /// Requested position of each switch: true sends the ball right.
    right: [bool; 3],
    set: [bool; 3],
    dest: usize,
    time: f32,
    parked: [bool; 3],
    signals: [Bank; 2],
    clear: u32,
    turn: Spinner,
    last: usize,
    chain: u64,
    bot_wait: f32,
    shunter: usize,
    gates: [usize; 2],
    fault: f32,
}

impl SignalBox {
    fn tip(i: usize, right: bool) -> V2 {
        // To send a ball right, the blade leans over the left-hand way.
        POINTS[i] + v(if right { -23.0 } else { 23.0 }, -39.0)
    }
    fn route(&self) -> usize {
        match (self.right[0], self.right[1], self.right[2]) {
            (false, false, _) => 0,
            (true, _, true) => 2,
            _ => 1,
        }
    }
    fn set_route(&mut self, s: usize) {
        self.right = [s == 2, s == 1, s == 2];
    }
    fn ticket(&mut self, g: &mut Core) {
        let free: Vec<usize> = (0..3).filter(|&i| !self.parked[i]).collect();
        if !free.is_empty() {
            self.dest = free[(g.rnd() * free.len() as f32) as usize % free.len()];
        }
        self.time = 40.0;
    }
}

impl Table for SignalBox {
    fn meta(&self) -> &'static Meta {
        &META
    }

    fn build(&mut self, g: &mut Core) {
        g.frame(Top::Chamfer, [Sling::Triangle; 2]);
        for m in [|p| p, mir as fn(V2) -> V2] {
            let mut w = |p: &[(f32, f32)]| {
                let q: Vec<V2> = p.iter().map(|&(x, y)| m(v(x, y))).collect();
                g.wall(&q);
            };
            w(&[(112.0, 118.0), (232.0, 185.0), (110.0, 285.0), (110.0, 320.0), (76.0, 356.0), (76.0, 440.0)]);
            w(&[(251.0, 232.0), (172.0, 297.0), (172.0, 330.0), (251.0, 390.0)]);
            w(&[(141.0, 350.0), (106.0, 385.0), (106.0, 445.0), (226.0, 445.0), (226.0, 420.0), (141.0, 350.0)]);
        }
        // Stop signal: trains crossing the top halt here and drop into the junction.
        g.add(Col::seg(v(251.0, 20.0), v(251.0, 88.0), 3.0).rest(0.12).solid());
        for (a, b) in [(76.0, 106.0), (226.0, 276.0), (396.0, 426.0)] {
            g.add(Col::seg(v(a, 450.0), v(b, 450.0), 1.5).oneway(v(0.0, 1.0)));
        }
        for i in 0..3 {
            self.blades[i] = g.add(Col::seg(POINTS[i], SignalBox::tip(i, false), 2.5).rest(0.2));
            g.sensor(POINTS[i] - v(0.0, 40.0), 24.0, POINT + i as u32);
            g.sensor_dir(STN[i], 22.0, STATION + i as u32, v(0.0, 1.0));
        }
        for (i, x) in [112.0, 278.0].into_iter().enumerate() {
            let s: Vec<_> =
                (0..3).map(|j| (v(x + j as f32 * 38.0, 460.0), v(x + 30.0 + j as f32 * 38.0, 460.0))).collect();
            self.signals[i] = Bank::new(g, SIGNAL + 3 * i as u32, &s);
        }
        g.add(Col::circ(v(251.0, 570.0), 24.0).kick(640.0).tag(BUFFER));
        for (i, x) in [150.0, 312.0].into_iter().enumerate() {
            self.gates[i] = g.add(Col::seg(v(x, 565.0), v(x + 40.0, 565.0), 3.0).kick(300.0).tag(TOY));
        }
        self.shunter = g.add(Col::seg(v(229.0, 640.0), v(273.0, 640.0), 5.0).kick(380.0).tag(SHUNTER));
        g.sensor(v(43.0, 520.0), 18.0, TABLE);
        g.sensor(v(459.0, 520.0), 18.0, ORBIT);
        self.set_route(0);
        self.ticket(g);
    }

    fn on_hit(&mut self, g: &mut Core, tag: u32, ball: u32, _at: V2) {
        match tag {
            STATION..=102 => {
                let s = (tag - STATION) as usize;
                g.sfx.push(Sfx::Lane);
                if g.multi {
                    self.chain = if s != self.last { self.chain + 1 } else { 1 };
                    self.last = s;
                    g.jackpot(15_000 * self.chain.min(6));
                } else if s == self.dest {
                    g.pay(5_000 + self.time as u64 * 200);
                    self.parked[s] = true;
                    if self.parked.iter().all(|p| *p) {
                        self.parked = [false; 3];
                        self.last = 9;
                        self.chain = 0;
                        g.lock(ball, false);
                        for p in STN {
                            let x = g.range(-60.0, 60.0);
                            g.spawn(p + v(0.0, 48.0), v(x, 90.0));
                        }
                        g.start_multi("RUSH HOUR");
                    } else {
                        g.lock(ball, true);
                        g.say(format!("PARKED AT {}", NAMES[s]));
                    }
                    self.ticket(g);
                } else {
                    g.pay(1_000);
                    g.say("WRONG PLATFORM");
                }
            }
            SIGNAL..=115 => {
                for i in 0..2 {
                    if let Some(done) = self.signals[i].hit(g, tag) {
                        g.pay(750);
                        self.time = (self.time + 5.0).min(60.0);
                        if done {
                            self.clear += 1;
                            g.mult = (g.mult + 1).min(6);
                            g.pay(5_000);
                            g.say(format!("SIGNALS CLEAR {}X", g.mult));
                            g.sfx.push(Sfx::Award);
                        }
                    }
                }
            }
            BUFFER => {
                g.pay(250);
                g.sfx.push(Sfx::Bumper);
            }
            TABLE | ORBIT => {
                g.pay(500);
                if tag == TABLE {
                    self.turn.push(g, ball);
                }
                // Express line: carries a climbing ball up to the junction.
                if let Some(b) = g.ball(ball).filter(|b| b.v.y < -120.0) {
                    b.v = v(b.v.x * 0.25, b.v.y.min(-1080.0));
                }
                g.sfx.push(Sfx::Lane);
            }
            TOY => {
                g.pay(400);
                g.sfx.push(Sfx::Target);
            }
            SHUNTER => {
                g.pay(750);
                g.sfx.push(Sfx::Bumper);
            }
            POINT..=132 => {
                g.pay(100);
                g.sfx.push(Sfx::Target);
            }
            _ => {}
        }
    }

    fn update(&mut self, g: &mut Core, dt: f32) {
        g.score += self.turn.update(g, dt) * 200;
        for b in &mut self.signals {
            b.update(g, dt);
        }
        if !g.multi && g.w.balls.iter().any(|b| !Core::in_lane(b)) {
            self.time -= dt;
            if self.time <= 0.0 {
                self.ticket(g);
                g.say("NEW TICKET");
            }
        }
        // Level crossing: the two barriers take turns to close.
        for i in 0..2 {
            g.w.cols[self.gates[i]].on = (g.t / 5.0) as usize % 2 == i;
        }
        // The shunter patrols the yard, and bolts when it runs away.
        let q = g.t * if g.mode_is(1) { 1.7 } else { 0.7 };
        let x = 251.0 + 105.0 * q.sin();
        g.w.cols[self.shunter].shape = Shape::Seg(v(x - 22.0, 640.0), v(x + 22.0, 640.0));
        if g.mode_is(2) {
            // Signal failure: the points change by themselves.
            self.fault -= dt;
            if self.fault <= 0.0 {
                self.fault = 1.8;
                self.action(g);
            }
        }
        for i in 0..3 {
            // Points stay locked while a ball stands on them.
            if self.set[i] != self.right[i] && !g.w.balls.iter().any(|b| (b.p - POINTS[i]).len() < 62.0) {
                self.set[i] = self.right[i];
                g.w.cols[self.blades[i]].shape = Shape::Seg(POINTS[i], SignalBox::tip(i, self.set[i]));
            }
        }
    }

    fn action(&mut self, g: &mut Core) {
        let n = (self.route() + 1) % 3;
        self.set_route(n);
        g.sfx.push(Sfx::Target);
    }

    fn bot(&mut self, g: &mut Core) {
        self.bot_wait -= 1.0 / 60.0;
        let want = if g.multi { (self.last + 1) % 3 } else { self.dest };
        if self.bot_wait <= 0.0 && self.route() != want {
            self.action(g);
            self.bot_wait = 0.7;
        }
    }

    fn multi_end(&mut self, g: &mut Core) {
        g.say("LINE CLEAR");
        self.ticket(g);
    }

    fn kit(&self) -> Spec {
        // Coal spilt along two sidings and the main line.
        let mut t = row(v(100.0, 492.0), v(402.0, 492.0), 14);
        t.extend(row(v(100.0, 610.0), v(402.0, 610.0), 14));
        t.extend(row(v(130.0, 85.0), v(372.0, 85.0), 11));
        let mut s = stack(28.0, 580.0, 2);
        s.extend(stack(474.0, 580.0, 2));
        Spec {
            word: "rail",
            letters: row(v(170.0, 690.0), v(332.0, 690.0), 4),
            trail: t,
            trail_name: "coal",
            trail_ch: b'.',
            drift_name: "lamps",
            drift_ch: b'*',
            drift: (v(251.0, 590.0), v(170.0, 85.0)),
            pegs: vec![v(110.0, 530.0), v(180.0, 530.0), v(392.0, 530.0), v(150.0, 610.0), v(110.0, 665.0), v(392.0, 665.0), v(200.0, 665.0), v(307.0, 85.0), v(90.0, 190.0), v(412.0, 190.0), v(100.0, 250.0), v(402.0, 250.0), v(150.0, 170.0), v(352.0, 170.0)],
            rails: vec![(v(190.0, 590.0), v(205.0, 605.0)), (v(312.0, 590.0), v(297.0, 605.0))],
            standups: s,
            tunnel_name: "tunnel",
            tunnel: (v(116.0, 556.0), v(398.0, 500.0)),
            exit: v(-60.0, 180.0),
        }
    }

    fn modes(&self) -> &'static [Mode; 4] {
        &[
            Mode { name: "night mail", hint: "side lanes", secs: 40.0, goal: 4, tags: &[121, 122] },
            Mode { name: "runaway", hint: "catch the shunter", secs: 35.0, goal: 4, tags: &[140] },
            Mode { name: "signal failure", hint: "hit the signals", secs: 45.0, goal: 4, tags: &[110, 111, 112, 113, 114, 115] },
            Mode { name: "rush job", hint: "any two stations", secs: 50.0, goal: 2, tags: &[100, 101, 102] },
        ]
    }
    fn starts(&self) -> &'static [u32] {
        &[140]
    }
    fn finale(&self) -> &'static str {
        "grand terminus"
    }
    fn skills(&self) -> &'static [u32] {
        &[100, 101, 102]
    }

    fn force(&self, b: &Ball, mode: Option<usize>) -> V2 {
        // Night mail: the side lanes run downhill towards the junction.
        let lane = b.p.x < 64.0 || (b.p.x > 438.0 && b.p.x < 482.0);
        v(0.0, if mode == Some(0) && lane && b.v.y < 0.0 { -GRAVITY * 0.7 } else { 0.0 })
    }

    fn draw(&self, a: &mut Ascii, g: &Core) {
        let to = self.route();
        for i in 0..3 {
            let want = if g.multi { i != self.last } else { i == self.dest };
            let t = if want { Tint } else if i == to { High } else { Dim };
            a.text(STN[i], &NAMES[i].to_lowercase(), t);
            if self.parked[i] {
                a.text(STN[i] - v(0.0, 20.0), "()", Mid);
            }
            a.line(POINTS[i], SignalBox::tip(i, self.set[i]), High);
        }
        let ch = [b'-', b'\\', b'|', b'/'][(self.turn.a.abs() * 2.0) as usize % 4];
        a.put(v(43.0, 520.0), ch, Mid);
        for (i, x) in [150.0, 312.0].into_iter().enumerate() {
            // Barrier post: crossed while closed.
            a.put(v(x - 6.0, 565.0), if g.w.cols[self.gates[i]].on { b'x' } else { b'|' }, Mid);
        }
        if let Shape::Seg(p, q) = g.w.cols[self.shunter].shape {
            a.text(p.lerp(q, 0.5), "[oo]", if g.mode_is(1) { Tint } else { Mid });
        }
    }


    fn sound(&self, s: Sfx) -> Vec<Voice> {
        match s {
            Sfx::Bumper => vec![note(Noise, 2600.0, 0.05, 0.4), note(Square, 220.0, 0.09, 0.3).to(160.0)],
            Sfx::Sling => vec![note(Noise, 3200.0, 0.05, 0.4), note(Tri, 180.0, 0.07, 0.4).to(90.0)],
            Sfx::Target => vec![note(Noise, 4200.0, 0.02, 0.5), note(Noise, 2400.0, 0.03, 0.4).at(0.05)],
            Sfx::Lane => vec![note(Tri, 784.0, 0.12, 0.35), note(Tri, 988.0, 0.2, 0.35).at(0.1)],
            Sfx::Spin => vec![note(Noise, 3500.0, 0.02, 0.35)],
            Sfx::Lock => vec![
                note(Tri, 311.0, 0.5, 0.35),
                note(Tri, 370.0, 0.5, 0.3),
                note(Noise, 900.0, 0.12, 0.4).at(0.5),
                note(Noise, 900.0, 0.12, 0.4).at(0.72),
            ],
            Sfx::Award => arp(Tri, &[523.0, 659.0, 784.0], 0.09, 0.2, 0.4),
            Sfx::Jackpot => [0.0, 0.22]
                .iter()
                .flat_map(|&d| [311.0, 370.0, 466.0].map(|f| note(Square, f, 0.2, 0.28).at(d)))
                .collect(),
            Sfx::Multi => {
                let mut o: Vec<Voice> =
                    (0..10).map(|i| note(Noise, 1100.0, 0.09, 0.45).at(0.3 + i as f32 * (0.17 - i as f32 * 0.009))).collect();
                o.extend([311.0, 392.0, 466.0].map(|f| note(Tri, f, 0.9, 0.3)));
                o
            }
            Sfx::Drain => vec![note(Tri, 330.0, 0.6, 0.45).to(147.0), note(Noise, 1500.0, 0.5, 0.3).to(200.0)],
            Sfx::Save => arp(Tri, &[659.0, 784.0], 0.12, 0.2, 0.4),
            Sfx::Over => arp(Tri, &[392.0, 330.0, 262.0, 196.0], 0.22, 0.4, 0.4),
            _ => cabinet(s),
        }
    }

    fn status(&self, g: &Core) -> Vec<(String, bool)> {
        let mut o = vec![(format!("Points set for {}", NAMES[self.route()]), g.multi || self.route() == self.dest)];
        if g.multi {
            o.push(("Vary the stations".into(), true));
        } else {
            o.push((format!("Ticket: {}", NAMES[self.dest]), true));
        }
        for i in 0..3 {
            o.push((format!("{} platform", NAMES[i]), self.parked[i]));
        }
        o.push((format!("Signals to clear: {}", self.signals[0].left(g) + self.signals[1].left(g)), false));
        o
    }
}
