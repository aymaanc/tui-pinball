//! Mycelium: feed nodes until bouncy threads join them and reshape the table.
use crate::audio::{note, Voice, Wave::*};
use crate::physics::*;
use crate::ascii::{Ascii, Tone::*};
use crate::kit::{row, stack, Spec, TOY};
use crate::table::*;

static META: Meta = Meta {
    key: "mycelium",
    name: "Mycelium",
    how: &[
        "hit nodes to feed them. ripe",
        "neighbours join by thread.",
        "link left to right for a",
        "multiball. the log starts a",
        "mode. mind the beetle.",
    ],
    tint: 0x8f9f84,
};
const NODES: [V2; 7] = [
    v(95.0, 250.0),
    v(215.0, 150.0),
    v(370.0, 190.0),
    v(165.0, 370.0),
    v(300.0, 310.0),
    v(85.0, 500.0),
    v(410.0, 440.0),
];
const EDGES: [(usize, usize); 8] = [(0, 1), (1, 2), (0, 3), (3, 4), (1, 4), (2, 4), (3, 5), (4, 6)];
const LEFT: [usize; 2] = [0, 5];
const RIGHT: [usize; 2] = [2, 6];
const NODE: u32 = 100;
const THREAD: u32 = 110;
const LOG: u32 = 120;
const PUFF: u32 = 121;
const BEETLE: u32 = 125;
const STOOLS: [V2; 4] = [v(125.0, 590.0), v(250.0, 420.0), v(405.0, 575.0), v(290.0, 235.0)];
const R0: f32 = 9.0;
const R1: f32 = 27.0;
const RIPE: f32 = 32.0;

#[derive(Default)]
pub struct Mycelium {
    first_node: usize,
    first_edge: usize,
    /// Growth 0..1 and seconds of ripeness left.
    grow: [f32; 7],
    ripe: [f32; 7],
    wear: [u32; 8],
    puff: Spinner,
    drone: f32,
    beetle: usize,
    stools: usize,
    bites: u32,
    burst: u32,
    /// Pause between jackpots, so one trapped ball cannot farm them.
    cool: f32,
}

impl Mycelium {
    fn feed(&mut self, g: &mut Core, i: usize, n: f32) {
        if self.ripe[i] > 0.0 {
            return;
        }
        self.grow[i] = (self.grow[i] + n).min(1.0);
        if self.grow[i] >= 1.0 {
            self.ripe[i] = RIPE;
            g.pay(2_500);
            g.sfx.push(Sfx::Award);
            for e in 0..EDGES.len() {
                if EDGES[e].0 == i || EDGES[e].1 == i {
                    self.wear[e] = 0;
                }
            }
            self.weave(g);
        }
    }
    fn live(&self, g: &Core, e: usize) -> bool {
        g.w.cols[self.first_edge + e].on
    }
    fn threads(&self, g: &Core) -> u64 {
        (0..EDGES.len()).filter(|&e| self.live(g, e)).count() as u64
    }
    /// Refresh threads, then see whether they span the table.
    fn weave(&mut self, g: &mut Core) {
        for (e, &(a, b)) in EDGES.iter().enumerate() {
            let on = self.ripe[a] > 0.0 && self.ripe[b] > 0.0 && self.wear[e] < 6;
            let c = &mut g.w.cols[self.first_edge + e];
            if on && !c.on {
                g.sfx.push(Sfx::Lock);
            }
            c.on = on;
        }
        if g.multi {
            return;
        }
        let mut seen = [false; 7];
        for i in LEFT {
            seen[i] = self.ripe[i] > 0.0;
        }
        for _ in 0..7 {
            for (e, &(a, b)) in EDGES.iter().enumerate() {
                if self.live(g, e) && (seen[a] || seen[b]) {
                    seen[a] = true;
                    seen[b] = true;
                }
            }
        }
        if RIGHT.iter().any(|&i| seen[i]) {
            g.pay(25_000);
            for i in 0..7 {
                if self.ripe[i] > 0.0 {
                    self.ripe[i] = RIPE;
                }
            }
            for x in [205.0, 330.0] {
                let q = g.range(-120.0, 120.0);
                g.spawn(v(x, 85.0), v(q, 60.0));
            }
            g.start_multi("BLOOM");
        }
    }
}

impl Table for Mycelium {
    fn meta(&self) -> &'static Meta {
        &META
    }

    fn build(&mut self, g: &mut Core) {
        g.frame(Top::Arch, [Sling::Posts; 2]);
        g.wall(&[v(20.0, 335.0), v(46.0, 356.0), v(20.0, 392.0)]);
        g.wall(&[v(482.0, 290.0), v(452.0, 318.0), v(482.0, 350.0)]);
        // Hollow log.
        g.wall(&[v(298.0, 565.0), v(338.0, 475.0)]);
        g.wall(&[v(345.0, 585.0), v(385.0, 495.0)]);
        self.first_node = g.w.cols.len();
        for (i, p) in NODES.iter().enumerate() {
            g.add(Col::circ(*p, R0).kick(430.0).tag(NODE + i as u32));
        }
        self.first_edge = g.w.cols.len();
        for (e, &(a, b)) in EDGES.iter().enumerate() {
            let i = g.add(Col::seg(NODES[a], NODES[b], 3.0).kick(420.0).rest(0.9).tag(THREAD + e as u32));
            g.w.cols[i].on = false;
        }
        // Toadstools come and go, one after another.
        self.stools = g.w.cols.len();
        for (i, p) in STOOLS.iter().enumerate() {
            g.add(Col::circ(*p, 15.0).kick(470.0).tag(TOY + i as u32));
        }
        self.beetle = g.add(Col::circ(v(251.0, 620.0), 14.0).kick(360.0).tag(BEETLE));
        g.sensor(v(342.0, 530.0), 22.0, LOG);
        g.sensor(v(205.0, 530.0), 22.0, PUFF);
    }

    fn force(&self, b: &Ball, mode: Option<usize>) -> V2 {
        if b.p.x > 482.0 {
            return v(0.0, 0.0);
        }
        match mode {
            // Wind blows left across the glade; spores drift upwards.
            Some(2) => v(-240.0, -60.0),
            Some(3) => v(0.0, -GRAVITY * 0.4),
            _ => v(0.0, 0.0),
        }
    }

    fn on_hit(&mut self, g: &mut Core, tag: u32, ball: u32, _at: V2) {
        match tag {
            NODE..=106 => {
                let i = (tag - NODE) as usize;
                g.pay(300);
                let f = [261.6, 293.7, 329.6, 392.0, 440.0, 523.3, 587.3][i];
                g.voices.push(note(Fm(2.0, 1.6), f * (1.0 + self.grow[i].floor()), 0.45, 0.4));
                // Rain makes everything grow faster.
                let n = if g.mode_is(0) { 0.6 } else { 0.34 };
                self.feed(g, i, n);
            }
            THREAD..=117 => {
                let e = (tag - THREAD) as usize;
                self.wear[e] += 1;
                if g.multi && self.cool <= 0.0 {
                    self.cool = 1.5;
                    let n = self.threads(g) * 6_000;
                    g.jackpot(n);
                } else {
                    g.pay(1_000);
                    g.sfx.push(Sfx::Sling);
                }
                self.weave(g);
            }
            TOY..=163 => {
                g.pay(600);
                g.sfx.push(Sfx::Bumper);
            }
            BEETLE => {
                g.pay(1_000);
                g.sfx.push(Sfx::Sling);
                self.bites += 1;
                if self.bites % 3 == 0 {
                    // It drops what it was carrying.
                    g.pay(5_000);
                    for i in [3, 4] {
                        self.feed(g, i, 0.5);
                    }
                }
            }
            LOG => {
                g.pay(1_500);
                g.sfx.push(Sfx::Lane);
                self.feed(g, 4, 0.34);
                self.feed(g, 6, 0.34);
            }
            PUFF => {
                self.puff.push(g, ball);
                let i = (g.rnd() * 7.0) as usize % 7;
                self.feed(g, i, 0.34);
            }
            _ => {}
        }
    }

    fn update(&mut self, g: &mut Core, dt: f32) {
        g.score += self.puff.update(g, dt) * 200;
        self.cool -= dt;
        for i in 0..STOOLS.len() {
            g.w.cols[self.stools + i].on = (g.t * 0.22 + i as f32 * 0.25).fract() < 0.6;
        }
        // The beetle wanders the forest floor, quicker when hunted.
        let q = g.t * if g.mode_is(1) { 1.1 } else { 0.55 };
        g.w.cols[self.beetle].shape =
            Shape::Circ(v(235.0 + 120.0 * q.sin(), 610.0 + 38.0 * (q * 2.3).sin()));
        let mut changed = false;
        for i in 0..7 {
            if self.ripe[i] > 0.0 {
                self.ripe[i] -= dt * if g.multi { 0.5 } else { 1.0 };
                if self.ripe[i] <= 0.0 {
                    // Spores: the node bursts and starts again.
                    self.grow[i] = 0.0;
                    self.burst += 1;
                    changed = true;
                    g.pay(1_500);
                    g.voices.push(note(Noise, 900.0, 0.3, 0.4).to(200.0));
                    if self.burst % 5 == 0 {
                        g.mult = (g.mult + 1).min(8);
                    }
                }
            }
            let goal = R0 + (R1 - R0) * self.grow[i];
            let r = &mut g.w.cols[self.first_node + i].rad;
            *r += (goal - *r) * (dt * 6.0).min(1.0);
        }
        if changed {
            self.weave(g);
        }
        self.drone -= dt;
        if self.drone <= 0.0 {
            self.drone = 3.0;
            for i in 0..=self.threads(g).min(4) {
                let f = [65.4, 98.0, 130.8, 164.8, 196.0][i as usize];
                g.voices.push(note(Fm(1.005, 1.2), f, 4.2, 0.1).swell(0.45));
            }
        }
    }

    fn multi_end(&mut self, g: &mut Core) {
        g.say("SPORES SETTLE");
        self.ripe = self.ripe.map(|r| r.min(0.01));
    }

    fn kit(&self) -> Spec {
        // Dewdrops spiral out through the undergrowth.
        let t: Vec<V2> = (0..38)
            .map(|i| polar(v(245.0, 500.0), 22.0 + 5.4 * i as f32, i as f32 * 2.4))
            .filter(|p| p.x > 45.0 && p.x < 455.0 && p.y < 720.0)
            .collect();
        Spec {
            word: "spore",
            letters: row(v(161.0, 676.0), v(341.0, 676.0), 5),
            trail: t,
            trail_name: "dew",
            trail_ch: b'.',
            drift_name: "fireflies",
            drift_ch: b'*',
            drift: (v(245.0, 480.0), v(185.0, 150.0)),
            pegs: vec![v(250.0, 235.0), v(150.0, 185.0), v(60.0, 430.0), v(215.0, 445.0), v(345.0, 395.0), v(260.0, 560.0), v(165.0, 640.0), v(430.0, 330.0), v(430.0, 630.0), v(110.0, 320.0), v(235.0, 320.0), v(330.0, 250.0), v(155.0, 440.0), v(250.0, 370.0), v(420.0, 240.0)],
            rails: vec![(v(255.0, 640.0), v(280.0, 650.0))],
            standups: stack(474.0, 385.0, 3),
            tunnel_name: "burrow",
            tunnel: (v(46.0, 615.0), v(440.0, 262.0)),
            exit: v(-100.0, 120.0),
        }
    }

    fn modes(&self) -> &'static [Mode; 4] {
        &[
            Mode { name: "rain", hint: "feed any node", secs: 40.0, goal: 8, tags: &[100, 101, 102, 103, 104, 105, 106] },
            Mode { name: "beetle hunt", hint: "three bites", secs: 40.0, goal: 3, tags: &[125] },
            Mode { name: "north wind", hint: "puffball and left side", secs: 40.0, goal: 5, tags: &[121, 100, 103, 105] },
            Mode { name: "moon spores", hint: "the high nodes", secs: 40.0, goal: 4, tags: &[100, 101, 102] },
        ]
    }
    fn starts(&self) -> &'static [u32] {
        &[120]
    }
    fn finale(&self) -> &'static str {
        "fairy ring"
    }
    fn skills(&self) -> &'static [u32] {
        &[100, 101, 102]
    }

    fn draw(&self, a: &mut Ascii, g: &Core) {
        for (i, p) in NODES.iter().enumerate() {
            if self.ripe[i] > 0.0 {
                let fading = self.ripe[i] < 5.0 && (g.t * 6.0).sin() > 0.0;
                a.put(*p, b'*', if fading { Dim } else { High });
            }
        }
        // Dotted hints of where threads could grow.
        for (e, &(p, q)) in EDGES.iter().enumerate() {
            if !self.live(g, e) {
                for k in 1..5 {
                    let u = k as f32 / 5.0;
                    a.put(NODES[p].lerp(NODES[q], u), b'.', Dim);
                }
            }
        }
        let puff = if self.puff.vel > 0.0 { "(:::)" } else { "(...)" };
        a.text(v(205.0, 530.0), puff, if g.mode_is(2) { Tint } else { Mid });
        if let Shape::Circ(p) = g.w.cols[self.beetle].shape {
            a.text(p, "}8{", if g.mode_is(1) { Tint } else { Mid });
        }
    }


    fn sound(&self, s: Sfx) -> Vec<Voice> {
        let pluck = |f: f32| note(Fm(2.0, 1.6), f, 0.4, 0.38);
        match s {
            Sfx::Sling => vec![note(Fm(2.0, 3.0), 196.0, 0.3, 0.45).to(210.0)],
            Sfx::Target | Sfx::Bumper => vec![pluck(392.0)],
            Sfx::Lane => vec![pluck(440.0), pluck(587.0).at(0.08)],
            Sfx::Spin => vec![note(Noise, 1800.0, 0.05, 0.2)],
            Sfx::Lock => vec![note(Sine, 196.0, 0.5, 0.35).to(784.0)],
            Sfx::Award => arp(Fm(2.0, 1.4), &[523.0, 659.0, 784.0, 1047.0], 0.08, 0.5, 0.3),
            Sfx::Jackpot => arp(Fm(2.0, 1.8), &[392.0, 523.0, 659.0, 784.0, 1047.0, 1319.0], 0.05, 0.6, 0.32),
            Sfx::Multi => {
                let mut o = arp(Fm(2.0, 1.4), &[262.0, 294.0, 330.0, 392.0, 440.0, 523.0, 587.0, 659.0, 784.0], 0.09, 0.8, 0.3);
                o.push(note(Sine, 65.0, 2.0, 0.6).to(131.0).swell(0.4));
                o
            }
            Sfx::Drain => vec![note(Fm(2.0, 2.0), 294.0, 0.9, 0.45).to(98.0), note(Noise, 600.0, 0.5, 0.25).to(150.0)],
            Sfx::Save => vec![pluck(523.0), pluck(784.0).at(0.12)],
            Sfx::Over => arp(Fm(2.0, 1.6), &[392.0, 330.0, 294.0, 220.0, 196.0], 0.22, 0.8, 0.35),
            _ => cabinet(s),
        }
    }

    fn status(&self, g: &Core) -> Vec<(String, bool)> {
        let ripe = self.ripe.iter().filter(|r| **r > 0.0).count();
        let n = self.threads(g);
        let mut o = vec![
            (format!("Ripe nodes: {ripe}/7"), ripe > 0),
            (format!("Live threads: {n}"), n > 0),
            ("Log feeds the right side".into(), false),
            ("Puffball feeds any node".into(), false),
        ];
        if g.multi {
            o.push((format!("Thread jackpot {}", commas(n * 6000)), true));
        } else {
            o.push(("Link left to right".into(), false));
        }
        o
    }
}
