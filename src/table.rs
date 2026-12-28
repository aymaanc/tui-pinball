//! Shared game rules and parts. A `Table` adds geometry, rules, art and sound.
use crate::audio::{note, Voice, Wave};
use crate::physics::*;
use crate::ascii::Ascii;
use crate::kit::{Kit, Spec};
use std::f32::consts::PI;

pub struct Meta {
    pub key: &'static str,
    pub name: &'static str,
    pub how: &'static [&'static str],
    /// The only colour a table has: a muted tint for whatever to aim at.
    pub tint: u32,
}

/// A timed challenge. Tables look at `Core::mode_is` to bend their physics.
pub struct Mode {
    pub name: &'static str,
    pub hint: &'static str,
    pub secs: f32,
    pub goal: u32,
    pub tags: &'static [u32],
}
pub struct Run {
    pub id: usize,
    pub left: f32,
    pub hits: u32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sfx {
    Flip,
    Launch,
    Bumper,
    Sling,
    Target,
    Lane,
    Spin,
    Lock,
    Award,
    Jackpot,
    Multi,
    Drain,
    Save,
    Tilt,
    Over,
}

pub trait Table {
    fn meta(&self) -> &'static Meta;
    fn build(&mut self, g: &mut Core);
    /// Marks beyond the walls and targets, which are drawn from the physics.
    fn draw(&self, a: &mut Ascii, g: &Core);
    /// This table's trail, word, catches, targets and tunnel.
    fn kit(&self) -> Spec;
    fn modes(&self) -> &'static [Mode; 4];
    /// Shots that start a mode.
    fn starts(&self) -> &'static [u32];
    fn finale(&self) -> &'static str;
    /// Candidates for the skill shot.
    fn skills(&self) -> &'static [u32];
    fn on_hit(&mut self, g: &mut Core, tag: u32, ball: u32, at: V2);
    fn update(&mut self, g: &mut Core, dt: f32);
    /// Runs before every physics step, for moving geometry.
    fn substep(&mut self, _g: &mut Core, _dt: f32) {}
    fn force(&self, _b: &Ball, _mode: Option<usize>) -> V2 {
        v(0.0, 0.0)
    }
    /// The table's own key (S).
    fn action(&mut self, _g: &mut Core) {}
    /// A flipper button went down (0 left, 1 right).
    fn flipped(&mut self, _side: usize) {}
    fn multi_end(&mut self, _g: &mut Core) {}
    /// Extra help for the headless player.
    fn bot(&mut self, _g: &mut Core) {}
    fn sound(&self, s: Sfx) -> Vec<Voice>;
    /// Panel lines: text and whether it is lit.
    fn status(&self, g: &Core) -> Vec<(String, bool)>;
}

pub const SLING_L: u32 = 1;
pub const SLING_R: u32 = 2;
const INLANE: u32 = 10;
const OUTLANE: u32 = 11;
pub const LANE_X: f32 = 501.0;

/// Flipper presses allowed in a quick burst, the pace that can be kept up
/// for ever (per second), and how long a mashed flipper stays down.
const FLIP_BURST: f32 = 4.0;
const FLIP_RATE: f32 = 2.0;
const FLIP_REST_SECS: f32 = 1.0;

pub struct Core {
    pub w: World,
    pub t: f32,
    pub score: u64,
    pub ball_no: u32,
    pub bonus: u64,
    pub mult: u32,
    pub save: f32,
    pub multi: bool,
    pub over: bool,
    pub tilted: bool,
    pub tilt: f32,
    pub charge: f32,
    pub charging: bool,
    pub serve: Vec<(f32, bool)>,
    auto: bool,
    pub msg: String,
    pub msg_t: f32,
    pub sfx: Vec<Sfx>,
    pub voices: Vec<Voice>,
    pub flash: [f32; 256],
    pub mode: Option<Run>,
    pub beaten: [bool; 4],
    last_mode: usize,
    /// Seconds of finale left.
    pub finale: f32,
    pub skill: Option<u32>,
    pub extra: u32,
    /// Seconds of double scoring left.
    pub double: f32,
    /// Modes started and beaten, then finales, for the simulator.
    pub started: [u32; 4],
    pub won: [u32; 4],
    pub finales: u32,
    pub multis: u32,
    pub jackpots: u32,
    pub rescues: u32,
    /// Hits per tag, for the simulator's report.
    pub tally: [u32; 256],
    rng: u32,
    next: u32,
}

#[derive(Clone, Copy)]
pub enum Sling {
    Triangle,
    Round(f32),
    Posts,
}

pub enum Top {
    Arch,
    Chamfer,
}

pub fn mir(p: V2) -> V2 {
    v(502.0 - p.x, p.y)
}

impl Core {
    fn new(seed: u32) -> Core {
        Core {
            w: World::new(),
            t: 0.0,
            score: 0,
            ball_no: 1,
            bonus: 0,
            mult: 1,
            save: 0.0,
            multi: false,
            over: false,
            tilted: false,
            tilt: 0.0,
            charge: 0.0,
            charging: false,
            serve: vec![(0.3, false)],
            auto: false,
            msg: String::new(),
            msg_t: 0.0,
            sfx: vec![],
            voices: vec![],
            flash: [0.0; 256],
            mode: None,
            beaten: [false; 4],
            // Each game begins with a different mode.
            last_mode: (seed.wrapping_mul(2654435761) >> 13) as usize % 4,
            finale: 0.0,
            skill: None,
            extra: 0,
            double: 0.0,
            started: [0; 4],
            won: [0; 4],
            finales: 0,
            multis: 0,
            jackpots: 0,
            rescues: 0,
            tally: [0; 256],
            rng: seed.wrapping_mul(2654435761) | 1,
            next: 0,
        }
    }

    pub fn rnd(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng >> 8) as f32 / 16777216.0
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.rnd()
    }

    pub fn mode_is(&self, id: usize) -> bool {
        self.mode.as_ref().is_some_and(|m| m.id == id)
    }

    pub fn wall(&mut self, pts: &[V2]) {
        for p in pts.windows(2) {
            self.w.cols.push(Col::seg(p[0], p[1], 3.0).solid());
        }
    }
    pub fn add(&mut self, c: Col) -> usize {
        self.w.cols.push(c);
        self.w.cols.len() - 1
    }
    pub fn sensor(&mut self, c: V2, r: f32, tag: u32) {
        self.w.sensors.push(Sensor { c, r, tag, dir: None });
    }
    pub fn sensor_dir(&mut self, c: V2, r: f32, tag: u32, dir: V2) {
        self.w.sensors.push(Sensor { c, r, tag, dir: Some(dir) });
    }

    /// Outer walls, plunger lane, slingshots and lanes every table shares.
    pub fn frame(&mut self, top: Top, slings: [Sling; 2]) {
        let mut o = vec![v(20.0, 990.0)];
        let (sep, gate) = match top {
            Top::Arch => {
                for i in 0..=32 {
                    o.push(polar(v(270.0, 270.0), 250.0, PI + PI * i as f32 / 32.0));
                }
                (200.0, 137.0)
            }
            Top::Chamfer => {
                o.extend([v(20.0, 150.0), v(150.0, 20.0), v(390.0, 20.0), v(520.0, 150.0)]);
                (175.0, 112.0)
            }
        };
        o.push(v(520.0, 990.0));
        self.wall(&o);
        self.wall(&[v(482.0, sep), v(482.0, 990.0)]);
        self.add(Col::seg(v(482.0, sep), v(482.0, gate), 1.5).oneway(v(-1.0, 0.0)).solid());
        self.add(Col::seg(v(482.0, 915.0), v(520.0, 915.0), 3.0).rest(0.2));
        for (i, m) in [|p| p, mir].into_iter().enumerate() {
            let q = |x, y| m(v(x, y));
            let tag = [SLING_L, SLING_R][i];
            self.wall(&[q(58.0, 705.0), q(58.0, 772.0), q(160.0, 843.0)]);
            match slings[i] {
                Sling::Triangle => {
                    self.wall(&[q(98.0, 690.0), q(98.0, 765.0), q(150.0, 803.0)]);
                    let face = Col::seg(q(98.0, 690.0), q(150.0, 803.0), 3.0);
                    self.add(face.kick(560.0).rest(0.6).tag(tag));
                }
                Sling::Round(r) => {
                    self.add(Col::circ(q(122.0, 745.0), r).kick(540.0).rest(0.6).tag(tag));
                }
                Sling::Posts => {
                    // Three small pins: loose, and easy to slip through.
                    for (x, y) in [(98.0, 700.0), (104.0, 758.0), (144.0, 782.0)] {
                        self.add(Col::circ(q(x, y), 9.0).kick(430.0).rest(0.6).tag(tag));
                    }
                }
            }
            self.sensor(q(78.0, 745.0), 14.0, INLANE);
            self.sensor(q(38.0, 760.0), 14.0, OUTLANE);
        }
    }

    pub fn say(&mut self, s: impl Into<String>) {
        self.msg = s.into().to_lowercase();
        self.msg_t = 2.6;
    }
    pub fn pay(&mut self, n: u64) {
        if !self.tilted {
            let n = if self.double > 0.0 { n * 2 } else { n };
            self.score += n;
            self.bonus += n / 20;
        }
    }
    pub fn jackpot(&mut self, n: u64) {
        self.jackpots += 1;
        self.pay(n);
        self.say(format!("jackpot {}", commas(n)));
        self.sfx.push(Sfx::Jackpot);
    }
    pub fn ball(&mut self, id: u32) -> Option<&mut Ball> {
        self.w.balls.iter_mut().find(|b| b.id == id)
    }
    pub fn spawn(&mut self, p: V2, vel: V2) -> u32 {
        self.next += 1;
        self.w.balls.push(ball(self.next, p, vel));
        self.next
    }
    /// Take a ball off the table and serve another from the plunger.
    pub fn lock(&mut self, id: u32, replace: bool) {
        self.w.balls.retain(|b| b.id != id);
        if replace {
            self.serve.push((0.8, true));
        }
        self.sfx.push(Sfx::Lock);
    }
    pub fn start_multi(&mut self, name: &str) {
        self.multi = true;
        self.multis += 1;
        self.save = self.save.max(10.0);
        self.say(name);
        self.sfx.push(Sfx::Multi);
    }
    pub fn in_lane(b: &Ball) -> bool {
        b.p.x > 485.0 && b.p.y > 200.0
    }
    pub fn waiting(&self) -> bool {
        self.w.balls.iter().any(|b| Core::in_lane(b) && b.p.y > 860.0 && b.v.len() < 60.0)
    }
}

pub fn commas(n: u64) -> String {
    let s = n.to_string();
    let mut o = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            o.push(',');
        }
        o.push(c);
    }
    o
}

/// A bank of drop targets sharing consecutive tags.
#[derive(Default)]
pub struct Bank {
    cols: Vec<usize>,
    tag: u32,
    pub reset: f32,
}
impl Bank {
    pub fn new(g: &mut Core, tag: u32, segs: &[(V2, V2)]) -> Bank {
        let cols = segs
            .iter()
            .enumerate()
            .map(|(i, s)| g.add(Col::seg(s.0, s.1, 4.0).tag(tag + i as u32)))
            .collect();
        Bank { cols, tag, reset: 0.0 }
    }
    /// Returns whether the bank is now complete, if `tag` belongs to it.
    pub fn hit(&mut self, g: &mut Core, tag: u32) -> Option<bool> {
        let i = tag.checked_sub(self.tag)? as usize;
        let c = *self.cols.get(i)?;
        if !g.w.cols[c].on {
            return None;
        }
        g.w.cols[c].on = false;
        g.sfx.push(Sfx::Target);
        let done = self.cols.iter().all(|&c| !g.w.cols[c].on);
        if done {
            self.reset = 1.5;
        }
        Some(done)
    }
    pub fn update(&mut self, g: &mut Core, dt: f32) {
        if self.reset > 0.0 {
            self.reset -= dt;
            if self.reset <= 0.0 {
                for &c in &self.cols {
                    g.w.cols[c].on = true;
                }
            }
        }
    }
    pub fn left(&self, g: &Core) -> usize {
        self.cols.iter().filter(|&&c| g.w.cols[c].on).count()
    }
}

/// A spinner: a pass through its sensor sets it whirling.
#[derive(Default)]
pub struct Spinner {
    pub a: f32,
    pub vel: f32,
    acc: f32,
}
impl Spinner {
    pub fn push(&mut self, g: &mut Core, id: u32) {
        let s = g.ball(id).map_or(300.0, |b| b.v.len());
        self.vel = (self.vel + s * 0.035).min(50.0);
    }
    /// Returns completed half turns.
    pub fn update(&mut self, g: &mut Core, dt: f32) -> u64 {
        self.a += self.vel * dt;
        self.acc += self.vel * dt;
        self.vel *= 1.0 - 1.1 * dt;
        if self.vel < 1.0 {
            self.vel = 0.0;
        }
        let n = (self.acc / PI) as u64;
        self.acc -= n as f32 * PI;
        if n > 0 {
            g.sfx.push(Sfx::Spin);
        }
        n
    }
}

pub struct Game {
    pub g: Core,
    pub t: Box<dyn Table>,
    pub kit: Kit,
    pub keys: [bool; 2],
    /// Recent presses per side, draining at FLIP_RATE a second.
    heat: [f32; 2],
    /// Seconds until an overworked side answers again.
    pub limp: [f32; 2],
    bot_t: [f32; 2],
    carry: f32,
    hits: Vec<Hit>,
}

impl Game {
    pub fn new(mut t: Box<dyn Table>, seed: u32) -> Game {
        let mut g = Core::new(seed);
        t.build(&mut g);
        assert!(g.w.sensors.len() <= 64);
        let kit = Kit::new(t.kit(), &mut g);
        Game { g, t, kit, keys: [false; 2], heat: [0.0; 2], limp: [0.0; 2], bot_t: [0.0; 2], carry: 0.0, hits: vec![] }
    }

    pub fn flip(&mut self, side: usize, down: bool) {
        if down && !self.keys[side] && !self.g.tilted && !self.g.over {
            if self.limp[side] > 0.0 {
                return;
            }
            self.heat[side] += 1.0;
            if self.heat[side] > FLIP_BURST {
                self.heat[side] = 0.0;
                self.limp[side] = FLIP_REST_SECS;
                self.g.say("flipper jammed: too fast");
                return;
            }
            self.g.sfx.push(Sfx::Flip);
            self.t.flipped(side);
        }
        self.keys[side] = down;
    }

    pub fn plunge(&mut self, down: bool) {
        let g = &mut self.g;
        if down {
            g.charging = true;
        } else if g.charging {
            g.charging = false;
            let c = g.charge;
            self.launch(c);
        }
    }

    fn launch(&mut self, c: f32) {
        let g = &mut self.g;
        let jitter = g.range(-25.0, 25.0);
        let mut any = false;
        for b in g.w.balls.iter_mut().filter(|b| Core::in_lane(b) && b.p.y > 860.0) {
            b.v.y = -(850.0 + 950.0 * c + jitter);
            any = true;
        }
        g.charge = 0.0;
        if any {
            g.sfx.push(Sfx::Launch);
        }
    }

    pub fn nudge(&mut self, d: V2) {
        let g = &mut self.g;
        if g.tilted || g.over {
            return;
        }
        for b in g.w.balls.iter_mut().filter(|b| !Core::in_lane(b) && !b.held) {
            b.v += d * 130.0;
        }
        g.tilt += 1.0;
        if g.tilt > 3.2 {
            g.tilted = true;
            g.save = 0.0;
            g.say("tilt");
            g.sfx.push(Sfx::Tilt);
        }
    }

    pub fn action(&mut self) {
        if !self.g.tilted && !self.g.over {
            self.t.action(&mut self.g);
        }
    }

    pub fn update(&mut self, dt: f32) {
        for s in 0..2 {
            self.heat[s] = (self.heat[s] - dt * FLIP_RATE).max(0.0);
            self.limp[s] = (self.limp[s] - dt).max(0.0);
        }
        let live = !self.g.tilted && !self.g.over;
        for f in &mut self.g.w.flip {
            f.up = self.keys[(f.side < 0.0) as usize] && live;
        }
        if self.g.charging {
            self.g.charge = (self.g.charge + dt * 0.9).min(1.0);
        }
        self.carry += dt * HZ;
        let n = self.carry as u32;
        self.carry -= n as f32;
        for _ in 0..n {
            self.t.substep(&mut self.g, 1.0 / HZ);
            let t = &self.t;
            let mode = self.g.mode.as_ref().map(|m| m.id);
            self.g.w.step(|b| t.force(b, mode));
            if !self.g.w.hits.is_empty() {
                std::mem::swap(&mut self.hits, &mut self.g.w.hits);
                let hits = std::mem::take(&mut self.hits);
                for h in &hits {
                    self.dispatch(*h);
                }
                self.hits = hits;
                self.hits.clear();
            }
        }
        self.t.update(&mut self.g, dt);
        self.kit.update(&mut self.g, dt);
        self.rules(dt);
        self.effects(dt);
    }

    fn dispatch(&mut self, h: Hit) {
        let g = &mut self.g;
        let (tag, ball, at) = match h {
            Hit::Col { tag, ball, at, speed, n } => {
                if tag <= SLING_R {
                    if speed < 60.0 {
                        return;
                    }
                    // A little scatter stops the ball settling into a loop.
                    let j = g.range(-70.0, 70.0);
                    if let Some(b) = g.ball(ball) {
                        b.v += n.perp() * j;
                    }
                    g.pay(110);
                    g.sfx.push(Sfx::Sling);
                }
                (tag, ball, at)
            }
            Hit::Sensor { tag, ball } => {
                let Some(b) = g.ball(ball) else { return };
                (tag, ball, b.p)
            }
        };
        match tag {
            INLANE => {
                g.pay(500);
                g.sfx.push(Sfx::Lane);
            }
            OUTLANE => g.pay(1000),
            _ => {}
        }
        g.flash[tag as usize & 255] = 1.0;
        g.tally[tag as usize & 255] += 1;
        if !g.tilted {
            self.t.on_hit(g, tag, ball, at);
            self.kit.hit(g, tag);
            if tag >= 100 {
                self.mode_hit(tag);
            }
        }
    }

    fn mode_hit(&mut self, tag: u32) {
        let g = &mut self.g;
        if let Some(s) = g.skill.take() {
            if s == tag {
                g.pay(10_000);
                g.say("skill shot");
                g.sfx.push(Sfx::Award);
            }
        }
        if g.finale > 0.0 {
            return g.pay(2_500);
        }
        let list = self.t.modes();
        if let Some(m) = &mut g.mode {
            let k = &list[m.id];
            if !k.tags.contains(&tag) {
                return;
            }
            m.hits += 1;
            if m.hits < k.goal {
                return g.pay(1_500);
            }
            g.won[m.id] += 1;
            g.beaten[m.id] = true;
            g.mode = None;
            let n = g.beaten.iter().filter(|b| **b).count();
            g.pay(15_000 * n as u64);
            g.say(format!("{} done", k.name));
            if n == 2 {
                g.extra += 1;
                g.say("extra ball");
            }
            g.sfx.push(Sfx::Award);
        } else if !g.multi && self.t.starts().contains(&tag) {
            if g.beaten.iter().all(|b| *b) {
                g.beaten = [false; 4];
                g.finale = 40.0;
                g.finales += 1;
                g.save = 15.0;
                g.serve.push((0.5, true));
                g.start_multi(self.t.finale());
                return;
            }
            let id = (1..=4).map(|k| (g.last_mode + k) % 4).find(|&i| !g.beaten[i]).unwrap();
            g.last_mode = id;
            g.started[id] += 1;
            g.mode = Some(Run { id, left: list[id].secs, hits: 0 });
            g.say(list[id].name);
            g.sfx.push(Sfx::Lane);
        }
    }

    fn rules(&mut self, dt: f32) {
        let g = &mut self.g;
        g.t += dt;
        g.finale = (g.finale - dt).max(0.0);
        g.double = (g.double - dt).max(0.0);
        g.tilt = (g.tilt - 0.45 * dt).max(0.0);
        // The ball saver only counts down while a ball is in play.
        if g.w.balls.iter().any(|b| !Core::in_lane(b)) {
            g.save = (g.save - dt).max(0.0);
            if let Some(m) = &mut g.mode {
                m.left -= dt;
                if m.left <= 0.0 {
                    let id = m.id;
                    g.mode = None;
                    g.say(format!("{} over", self.t.modes()[id].name));
                }
            }
        }
        // Drains.
        let before = g.w.balls.len();
        g.w.balls.retain(|b| b.p.y < 978.0 && b.p.x.is_finite() && b.p.y.is_finite());
        for _ in g.w.balls.len()..before {
            if g.save > 0.0 && !g.tilted {
                g.serve.push((0.5, true));
                g.say("ball saved");
                g.sfx.push(Sfx::Save);
            } else {
                g.sfx.push(Sfx::Drain);
            }
        }
        if g.multi && g.w.balls.len() + g.serve.len() <= 1 {
            g.multi = false;
            g.finale = 0.0;
            self.t.multi_end(g);
        }
        // Serving.
        let lane_free = !g.w.balls.iter().any(Core::in_lane);
        for s in &mut g.serve {
            s.0 -= dt;
        }
        if lane_free && !g.over {
            if let Some(i) = g.serve.iter().position(|s| s.0 <= 0.0) {
                g.auto = g.serve.remove(i).1;
                if !g.auto {
                    let k = self.t.skills();
                    g.skill = Some(k[(g.rnd() * k.len() as f32) as usize % k.len()]);
                }
                g.spawn(v(LANE_X, 885.0), v(0.0, 0.0));
            }
        }
        // Anti-stall: a ball that goes nowhere gets a shove.
        let cradle = g.w.flip.iter().any(|f| f.up);
        let mut kicked = false;
        for i in 0..g.w.balls.len() {
            let b = &mut g.w.balls[i];
            let resting = b.held || Core::in_lane(b) || (cradle && b.p.y > 760.0);
            if resting || (b.p - b.anchor).len() > 26.0 {
                b.anchor = b.p;
                b.still = 0.0;
                continue;
            }
            b.still += dt;
            if b.still > 2.5 {
                b.still = 0.0;
                let (x, y) = (g.range(-420.0, 420.0), g.range(-600.0, -250.0));
                g.w.balls[i].v = v(x, y);
                kicked = true;
            }
        }
        if kicked {
            g.rescues += 1;
        }
        if g.auto && g.waiting() {
            g.auto = false;
            let c = self.g.range(0.72, 1.0);
            return self.launch(c);
        }
        // End of ball.
        if g.w.balls.is_empty() && g.serve.is_empty() && !g.over {
            let b = if g.tilted { 0 } else { g.bonus * g.mult as u64 };
            g.score += b;
            if b > 0 {
                g.say(format!("bonus {}", commas(b)));
            }
            g.bonus = 0;
            g.mult = 1;
            g.mode = None;
            g.finale = 0.0;
            g.tilted = false;
            g.tilt = 0.0;
            if g.extra > 0 {
                g.extra -= 1;
                g.say("same player, extra ball");
                g.serve.push((1.2, false));
            } else if g.ball_no >= 3 {
                g.over = true;
                g.say("game over");
                g.sfx.push(Sfx::Over);
            } else {
                g.ball_no += 1;
                g.serve.push((1.2, false));
            }
        }
        // Arm the saver as a fresh ball leaves the lane by hand.
        if g.save == 0.0 && !g.multi && !g.tilted {
            for b in &g.w.balls {
                if Core::in_lane(b) && b.p.y > 860.0 {
                    g.save = 8.0;
                }
            }
        }
    }

    fn effects(&mut self, dt: f32) {
        let g = &mut self.g;
        for f in &mut g.flash {
            *f = (*f - dt * 4.0).max(0.0);
        }
        g.msg_t = (g.msg_t - dt).max(0.0);
        let mut last = None;
        for s in std::mem::take(&mut g.sfx) {
            if last != Some(s) {
                g.voices.extend(self.t.sound(s));
            }
            last = Some(s);
        }
    }

    /// Simple player used by the simulator and the menu's attract mode.
    pub fn bot(&mut self, dt: f32) {
        if self.g.waiting() && !self.g.charging {
            self.g.charge = self.g.range(0.35, 0.95);
            let c = self.g.charge;
            self.launch(c);
        }
        for s in 0..2 {
            self.bot_t[s] -= dt;
            let near = self.g.w.flip.iter().filter(|f| (f.side < 0.0) as usize == s).any(|f| {
                self.g.w.balls.iter().any(|b| {
                    let (x, y) = ((b.p.x - f.pivot.x) * f.side, b.p.y - f.pivot.y);
                    x > 14.0 && x < f.len + 10.0 && y > -35.0 && y < 55.0 && b.v.y > -80.0
                })
            });
            if self.keys[s] {
                if self.bot_t[s] <= 0.0 {
                    self.flip(s, false);
                    self.bot_t[s] = 0.08;
                }
            } else if near && self.bot_t[s] <= 0.0 && self.g.rnd() < 0.22 {
                self.flip(s, true);
                self.bot_t[s] = 0.18;
            }
        }
        if !self.g.over {
            self.t.bot(&mut self.g);
        }
    }

}

/// Rising arpeggio helper for awards.
pub fn arp(w: Wave, fs: &[f32], step: f32, dur: f32, vol: f32) -> Vec<Voice> {
    fs.iter().enumerate().map(|(i, f)| note(w, *f, dur, vol).at(i as f32 * step)).collect()
}

/// Mechanical sounds common to every table.
pub fn cabinet(s: Sfx) -> Vec<Voice> {
    match s {
        Sfx::Flip => vec![
            note(Wave::Noise, 1800.0, 0.035, 0.45),
            note(Wave::Sine, 150.0, 0.05, 0.4).to(70.0),
        ],
        Sfx::Launch => vec![
            note(Wave::Noise, 500.0, 0.25, 0.4).to(2500.0),
            note(Wave::Sine, 90.0, 0.12, 0.5).to(50.0),
        ],
        Sfx::Tilt => vec![note(Wave::Square, 110.0, 0.8, 0.35).to(45.0)],
        _ => vec![],
    }
}

/// Balls frozen in a pocket until their timer runs out.
#[derive(Default)]
pub struct Holder(Vec<(u32, f32)>);
impl Holder {
    pub fn grab(&mut self, g: &mut Core, id: u32, at: V2, secs: f32) {
        if let Some(b) = g.ball(id) {
            b.p = at;
            b.v = v(0.0, 0.0);
            b.held = true;
            self.0.push((id, secs));
        }
    }
    /// Ids whose time is up; they are free to move again.
    pub fn due(&mut self, g: &mut Core, dt: f32) -> Vec<u32> {
        let mut out = vec![];
        self.0.retain_mut(|h| {
            h.1 -= dt;
            if h.1 <= 0.0 {
                out.push(h.0);
            }
            h.1 > 0.0
        });
        for id in &out {
            if let Some(b) = g.ball(*id) {
                b.held = false;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tables;

    /// Roll a ball down an inlane, flip at every moment it is on the flipper,
    /// and count how many timings reach each tag before the ball comes back.
    fn shots(i: usize) -> [u32; 256] {
        let mut hit = [0; 256];
        for side in 0..2 {
            for step in 0..160 {
                let mut g = Game::new(tables::make(i), 7);
                g.g.serve = vec![(1e9, true)];
                // Vary the phase of anything that moves by itself.
                for _ in 0..step * 7 {
                    g.update(1.0 / 60.0);
                }
                let p = v(78.0, 715.0);
                g.g.spawn(if side == 0 { p } else { mir(p) }, v(0.0, 0.0));
                let at = 0.35 + step as f32 * 0.0125;
                let (mut t, mut seen) = (0.0, false);
                while t < at + 3.5 && !g.g.w.balls.is_empty() {
                    g.flip(side, t >= at && t < at + 0.2);
                    if t >= at && !seen {
                        g.g.tally = [0; 256];
                        seen = true;
                    }
                    g.update(1.0 / 120.0);
                    t += 1.0 / 120.0;
                    if t > at + 0.3 && g.g.w.balls.iter().all(|b| b.p.y > 760.0) {
                        break;
                    }
                }
                for (h, n) in hit.iter_mut().zip(g.g.tally) {
                    *h += (n > 0) as u32;
                }
            }
        }
        hit
    }

    /// Tags a player must be able to reach from the flippers, by table.
    const NEED: [&[u32]; 6] = [
        &[112, 131, 132, 133, 134, 140, 141],
        &[104, 106, 108, 120, 121],
        &[100, 113, 114, 121, 122, 140],
        &[102, 120, 121, 122],
        &[100, 101, 103, 104, 106, 120],
        &[111, 114, 120, 121, 122, 123, 124],
    ];
    fn check(i: usize) {
        let h = shots(i);
        let all: Vec<_> = (100..256).filter(|&t| h[t] > 0).map(|t| (t, h[t])).collect();
        println!("{} {all:?}", tables::make(i).meta().key);
        for &t in NEED[i] {
            assert!(h[t as usize] > 0, "{} cannot reach {t}", tables::make(i).meta().key);
        }
    }
    /// Lists the obstacles worth removing: TABLE=n cargo test prune -- --ignored
    #[test]
    #[ignore]
    fn prune() {
        let i: usize = std::env::var("TABLE").unwrap().parse().unwrap();
        let score = || {
            let h = shots(i);
            NEED[i].iter().map(|&t| [0, 6, 9, 11, 12][h[t as usize].min(4) as usize]).sum::<u32>()
        };
        let k = tables::make(i).kit();
        let mut best = score();
        let start = best;
        for id in (0..k.pegs.len()).chain((0..k.rails.len()).map(|r| 100 + r)) {
            crate::kit::SKIP.with(|s| s.borrow_mut().push(id));
            let s = score();
            if s > best + 1 {
                best = s;
            } else {
                crate::kit::SKIP.with(|s| s.borrow_mut().pop());
            }
        }
        let gone = crate::kit::SKIP.with(|s| s.borrow().clone());
        println!("PRUNE {i} {start} -> {best} of {} drop {gone:?}", NEED[i].len() * 12);
    }
    /// Presses one side at a steady pace for five seconds; counts jams.
    fn mash(per_sec: f32) -> u32 {
        let mut g = Game::new(tables::make(0), 1);
        let (mut jams, mut was, mut next) = (0, false, 0.0);
        for i in 0..600 {
            let t = i as f32 / 120.0;
            if t >= next {
                g.flip(0, true);
                next += 1.0 / per_sec;
            } else {
                g.flip(0, false);
            }
            g.update(1.0 / 120.0);
            let limp = g.limp[0] > 0.0;
            jams += (limp && !was) as u32;
            was = limp;
            assert!(!limp || !g.g.w.flip.iter().any(|f| f.side > 0.0 && f.up));
            assert_eq!(g.limp[1], 0.0);
        }
        jams
    }
    #[test]
    fn mashing_jams_the_flipper() {
        assert_eq!(mash(1.9), 0);
        assert!(mash(6.0) >= 2);
    }
    #[test]
    fn panel_text_fits() {
        for i in 0..tables::COUNT {
            let mut g = Game::new(tables::make(i), 3);
            for l in g.t.meta().how {
                assert!(l.len() <= crate::hud::WIDTH, "{l}");
            }
            for m in g.t.modes() {
                assert!(m.hint.len() + 4 <= crate::hud::WIDTH, "{}", m.hint);
            }
            for multi in [false, true] {
                g.g.multi = multi;
                for (s, _) in g.t.status(&g.g).into_iter().chain(g.kit.status()) {
                    // Four columns go to the check box.
                    assert!(s.len() + 4 <= crate::hud::WIDTH, "{s}");
                }
            }
        }
    }
    #[test]
    fn shots_low_water() {
        check(0);
    }
    #[test]
    fn shots_escapement() {
        check(1);
    }
    #[test]
    fn shots_signal_box() {
        check(2);
    }
    #[test]
    fn shots_gather() {
        check(3);
    }
    #[test]
    fn shots_mycelium() {
        check(4);
    }
    #[test]
    fn shots_coin_op() {
        check(5);
    }
}
