//! Fixed-step 2D physics: balls against capsules, circles and flippers.
use std::ops::{Add, AddAssign, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct V2 {
    pub x: f32,
    pub y: f32,
}
pub const fn v(x: f32, y: f32) -> V2 {
    V2 { x, y }
}
impl V2 {
    pub fn dot(self, o: V2) -> f32 {
        self.x * o.x + self.y * o.y
    }
    pub fn len(self) -> f32 {
        self.x.hypot(self.y)
    }
    pub fn unit(self) -> V2 {
        let l = self.len();
        if l < 1e-6 { v(0.0, -1.0) } else { self * (1.0 / l) }
    }
    /// Perpendicular; also the velocity of a point under unit rotation.
    pub fn perp(self) -> V2 {
        v(-self.y, self.x)
    }
    pub fn lerp(self, o: V2, t: f32) -> V2 {
        self + (o - self) * t
    }
}
pub fn polar(c: V2, r: f32, a: f32) -> V2 {
    v(c.x + r * a.cos(), c.y + r * a.sin())
}
impl Add for V2 {
    type Output = V2;
    fn add(self, o: V2) -> V2 {
        v(self.x + o.x, self.y + o.y)
    }
}
impl Sub for V2 {
    type Output = V2;
    fn sub(self, o: V2) -> V2 {
        v(self.x - o.x, self.y - o.y)
    }
}
impl Mul<f32> for V2 {
    type Output = V2;
    fn mul(self, k: f32) -> V2 {
        v(self.x * k, self.y * k)
    }
}
impl Neg for V2 {
    type Output = V2;
    fn neg(self) -> V2 {
        v(-self.x, -self.y)
    }
}
impl AddAssign for V2 {
    fn add_assign(&mut self, o: V2) {
        *self = *self + o;
    }
}

// Feel: every tuning constant for the ball and flippers lives here.
pub const HZ: f32 = 960.0;
pub const GRAVITY: f32 = 800.0;
pub const BALL_R: f32 = 9.0;
pub const MAX_SPEED: f32 = 2600.0;
pub const FLIP_LEN: f32 = 72.0;
pub const FLIP_REST: f32 = 0.60;
pub const FLIP_UP: f32 = -0.50;
pub const FLIP_SPEED: f32 = 21.0;
pub const FLIP_RETURN: f32 = 11.0;
pub const FLIP_BOUNCE: f32 = 0.42;
pub const WALL_BOUNCE: f32 = 0.45;

#[derive(Clone, Debug)]
pub struct Ball {
    pub p: V2,
    pub v: V2,
    pub id: u32,
    /// Frozen while a table animates it.
    pub held: bool,
    /// Gather: 0 cold .. 1 white hot.
    pub heat: f32,
    /// Multiplies the restitution of whatever is hit.
    pub bounce: f32,
    pub inside: u64,
    pub anchor: V2,
    pub still: f32,
}

#[derive(Clone, Copy, Debug)]
pub enum Shape {
    Seg(V2, V2),
    Circ(V2),
}

#[derive(Clone, Debug)]
pub struct Col {
    pub shape: Shape,
    pub rad: f32,
    pub rest: f32,
    /// Minimum speed given to the ball along the contact normal.
    pub kick: f32,
    pub tag: u32,
    pub on: bool,
    /// Only blocks balls moving against this direction.
    pub oneway: Option<V2>,
    /// Rotation (centre, rad/s) of a moving part.
    pub spin: Option<(V2, f32)>,
    /// Plain wall, drawn faintly.
    pub wall: bool,
}

impl Col {
    pub fn seg(a: V2, b: V2, rad: f32) -> Col {
        Col {
            shape: Shape::Seg(a, b),
            rad,
            rest: WALL_BOUNCE,
            kick: 0.0,
            tag: 0,
            on: true,
            oneway: None,
            spin: None,
            wall: false,
        }
    }
    pub fn circ(c: V2, rad: f32) -> Col {
        Col { shape: Shape::Circ(c), ..Col::seg(c, c, rad) }
    }
    pub fn tag(mut self, t: u32) -> Col {
        self.tag = t;
        self
    }
    pub fn kick(mut self, k: f32) -> Col {
        self.kick = k;
        self
    }
    pub fn rest(mut self, k: f32) -> Col {
        self.rest = k;
        self
    }
    pub fn solid(mut self) -> Col {
        self.wall = true;
        self
    }
    pub fn oneway(mut self, d: V2) -> Col {
        self.oneway = Some(d.unit());
        self
    }
}

/// A region that reports a ball entering it.
#[derive(Clone, Debug)]
pub struct Sensor {
    pub c: V2,
    pub r: f32,
    pub tag: u32,
    pub dir: Option<V2>,
}

#[derive(Clone, Debug)]
pub struct Flipper {
    pub pivot: V2,
    /// +1 for the left flipper, -1 for the right.
    pub side: f32,
    pub len: f32,
    /// Angle for the left flipper; mirrored for the right.
    pub ang: f32,
    pub vel: f32,
    pub up: bool,
}
impl Flipper {
    pub fn tip(&self) -> V2 {
        self.pivot + v(self.ang.cos() * self.side, self.ang.sin()) * self.len
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Hit {
    Col { tag: u32, ball: u32, speed: f32, at: V2, n: V2 },
    Sensor { tag: u32, ball: u32 },
}

pub struct World {
    pub balls: Vec<Ball>,
    pub cols: Vec<Col>,
    pub sensors: Vec<Sensor>,
    pub flip: Vec<Flipper>,
    pub hits: Vec<Hit>,
}

fn closest(p: V2, a: V2, b: V2) -> (V2, f32) {
    let e = b - a;
    let t = ((p - a).dot(e) / e.dot(e).max(1e-6)).clamp(0.0, 1.0);
    (a + e * t, t)
}

impl World {
    pub fn new() -> World {
        let f = |x, side| Flipper { pivot: v(x, 850.0), side, len: FLIP_LEN, ang: FLIP_REST, vel: 0.0, up: false };
        World {
            balls: vec![],
            cols: vec![],
            sensors: vec![],
            flip: vec![f(168.0, 1.0), f(334.0, -1.0)],
            hits: vec![],
        }
    }

    /// An extra flipper, worked by the same key as the main one on its side.
    pub fn upper(&mut self, pivot: V2, side: f32, len: f32) {
        self.flip.push(Flipper { pivot, side, len, ang: FLIP_REST, vel: 0.0, up: false });
    }

    pub fn step(&mut self, force: impl Fn(&Ball) -> V2) {
        let dt = 1.0 / HZ;
        for f in &mut self.flip {
            let (goal, speed) = if f.up { (FLIP_UP, -FLIP_SPEED) } else { (FLIP_REST, FLIP_RETURN) };
            let next = f.ang + speed * dt;
            let done = if f.up { next <= goal } else { next >= goal };
            f.vel = if done { 0.0 } else { speed };
            f.ang = if done { goal } else { next };
        }
        for i in 0..self.balls.len() {
            if self.balls[i].held {
                continue;
            }
            let acc = v(0.0, GRAVITY) + force(&self.balls[i]);
            let b = &mut self.balls[i];
            b.v += acc * dt;
            let sp = b.v.len();
            if sp > MAX_SPEED {
                b.v = b.v * (MAX_SPEED / sp);
            }
            b.p += b.v * dt;
            for c in self.cols.iter().filter(|c| c.on) {
                let q = match c.shape {
                    Shape::Circ(q) => q,
                    Shape::Seg(p, q) => closest(b.p, p, q).0,
                };
                let d = b.p - q;
                let reach = c.rad + BALL_R;
                let d2 = d.dot(d);
                if d2 >= reach * reach {
                    continue;
                }
                if let Some(dir) = c.oneway {
                    if d.dot(dir) <= 0.0 || b.v.dot(dir) >= 0.0 {
                        continue;
                    }
                }
                let n = d.unit();
                let surf = c.spin.map_or(v(0.0, 0.0), |(o, w)| (q - o).perp() * w);
                let speed = bounce(b, n, reach - d2.sqrt(), surf, c.rest, c.kick);
                if c.spin.is_some() {
                    let t = n.perp();
                    b.v += t * ((surf - b.v).dot(t) * 0.03);
                }
                if c.tag != 0 && speed > 12.0 {
                    self.hits.push(Hit::Col { tag: c.tag, ball: b.id, speed, at: q + n * c.rad, n });
                }
            }
            for f in &self.flip {
                let (q, t) = closest(b.p, f.pivot, f.tip());
                let reach = 10.0 - 3.0 * t + BALL_R;
                let d = b.p - q;
                if d.dot(d) < reach * reach {
                    let surf = (q - f.pivot).perp() * (f.vel * f.side);
                    bounce(b, d.unit(), reach - d.len(), surf, FLIP_BOUNCE, 0.0);
                }
            }
            for (k, s) in self.sensors.iter().enumerate() {
                let bit = 1u64 << k;
                let d = b.p - s.c;
                let now = d.dot(d) < s.r * s.r;
                if now && b.inside & bit == 0 && s.dir.is_none_or(|q| q.dot(b.v) > 0.0) {
                    self.hits.push(Hit::Sensor { tag: s.tag, ball: b.id });
                }
                b.inside = if now { b.inside | bit } else { b.inside & !bit };
            }
        }
        // Equal-mass ball collisions, for multiball.
        for i in 0..self.balls.len() {
            for j in i + 1..self.balls.len() {
                let (l, r) = self.balls.split_at_mut(j);
                let (a, b) = (&mut l[i], &mut r[0]);
                let d = b.p - a.p;
                let gap = 2.0 * BALL_R - d.len();
                if gap <= 0.0 || a.held || b.held {
                    continue;
                }
                let n = d.unit();
                a.p += n * (-gap * 0.5);
                b.p += n * (gap * 0.5);
                let rel = (b.v - a.v).dot(n);
                if rel < 0.0 {
                    a.v += n * (rel * 0.95);
                    b.v += n * (-rel * 0.95);
                }
            }
        }
    }
}

/// Push the ball out and reflect it off a possibly moving surface.
/// Returns the closing speed.
fn bounce(b: &mut Ball, n: V2, depth: f32, surf: V2, rest: f32, kick: f32) -> f32 {
    b.p += n * depth;
    let rel = b.v - surf;
    let vn = rel.dot(n);
    if vn >= 0.0 {
        return 0.0;
    }
    // Slow contacts do not bounce, so a ball can roll and be cradled.
    let e = if vn > -30.0 { 0.0 } else { (rest * b.bounce).min(1.05) };
    b.v += n * (-(1.0 + e) * vn);
    if vn < -30.0 {
        let t = n.perp();
        b.v += t * ((surf - b.v).dot(t) * 0.02);
    }
    if kick > 0.0 && vn < -12.0 {
        let k = b.v.dot(n);
        if k < kick {
            b.v += n * (kick - k);
        }
    }
    -vn
}

pub fn ball(id: u32, p: V2, vel: V2) -> Ball {
    Ball {
        p,
        v: vel,
        id,
        held: false,
        heat: 0.6,
        bounce: 1.0,
        inside: 0,
        anchor: p,
        still: 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn none(_: &Ball) -> V2 {
        v(0.0, 0.0)
    }
    #[test]
    fn no_tunnelling_at_top_speed() {
        for k in 0..60 {
            let mut w = World::new();
            w.cols.push(Col::seg(v(-2000.0, 300.0), v(2500.0, 300.0), 3.0));
            let a = 0.5 + k as f32 * 0.035;
            w.balls.push(ball(0, v(270.0, 500.0 + k as f32 * 0.13), v(a.cos(), -a.sin()) * MAX_SPEED));
            for _ in 0..400 {
                w.step(none);
                assert!(w.balls[0].p.y > 300.0, "angle {a}");
            }
        }
    }
    #[test]
    fn bounce_loses_energy() {
        let mut w = World::new();
        w.cols.push(Col::seg(v(0.0, 300.0), v(540.0, 300.0), 3.0));
        w.balls.push(ball(0, v(270.0, 100.0), v(0.0, 0.0)));
        let mut top = f32::MAX;
        let mut hit = false;
        for _ in 0..2600 {
            w.step(none);
            hit |= w.balls[0].v.y < 0.0;
            if hit {
                top = top.min(w.balls[0].p.y);
            }
        }
        assert!(top > 200.0 && top < 280.0, "{top}");
        assert!((w.balls[0].p.y - 288.0).abs() < 1.0);
    }
    #[test]
    fn flipper_launches_ball() {
        let mut w = World::new();
        w.balls.push(ball(0, v(215.0, 840.0), v(0.0, 0.0)));
        for _ in 0..120 {
            w.step(none);
        }
        w.flip[0].up = true;
        let mut best: f32 = 0.0;
        for _ in 0..100 {
            w.step(none);
            best = best.min(w.balls[0].v.y);
        }
        assert!(best < -900.0, "{best}");
    }
    #[test]
    fn oneway_gate() {
        let mut w = World::new();
        w.cols.push(Col::seg(v(100.0, 0.0), v(100.0, 200.0), 3.0).oneway(v(-1.0, 0.0)));
        w.balls.push(ball(0, v(150.0, 50.0), v(-600.0, 0.0)));
        w.balls.push(ball(1, v(50.0, 150.0), v(600.0, 0.0)));
        for _ in 0..120 {
            w.step(none);
        }
        assert!(w.balls[0].p.x < 90.0 && w.balls[1].p.x < 90.0);
    }
}
