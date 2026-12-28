//! Draws the table as quiet line art on the terminal's own background. Walls
//! and targets come straight from the physics; tables only add small marks.
use crate::physics::{v, Shape, V2};
use crate::table::Game;
use std::fmt::Write;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tone {
    Dim,
    Mid,
    High,
    /// The table's one muted colour: aim here.
    Tint,
}
use Tone::*;

pub const GREY: [u32; 3] = [0x4c4f55, 0x7a7e86, 0xc4c7cd];

#[derive(Clone, Copy, PartialEq)]
struct Cell {
    ch: u8,
    tone: Tone,
}
const BLANK: Cell = Cell { ch: b' ', tone: Dim };

/// Halfway between the main flippers.
const MIDDLE: f32 = 251.0;

pub struct Ascii {
    pub cols: usize,
    pub rows: usize,
    cells: Vec<Cell>,
    shown: Vec<Cell>,
    tint: u32,
    s: V2,
}

impl Ascii {
    /// `aspect` is cell height over cell width.
    pub fn new(rows: usize, aspect: f32) -> Ascii {
        let cols = (rows as f32 * aspect * crate::W / crate::H).round() as usize;
        Ascii {
            cols,
            rows,
            cells: vec![BLANK; cols * rows],
            shown: vec![],
            tint: 0,
            s: v(cols as f32 / crate::W, rows as f32 / crate::H),
        }
    }

    pub fn draw(&mut self, game: &Game, paused: bool) {
        let g = &game.g;
        let tint = game.t.meta().tint;
        if tint != self.tint {
            self.tint = tint;
            self.shown.clear();
        }
        self.cells.fill(BLANK);
        // First, so that walls and targets stay on top.
        game.kit.draw(self);
        let want: &[u32] = match &g.mode {
            Some(m) => game.t.modes()[m.id].tags,
            None => &[],
        };
        let tone = |tag: u32| {
            if g.flash[tag as usize & 255] > 0.0 {
                High
            } else if want.contains(&tag) || g.skill == Some(tag) {
                Tint
            } else {
                Mid
            }
        };
        for pass in [true, false] {
            for c in g.w.cols.iter().filter(|c| c.on && c.wall == pass) {
                if !c.wall && c.tag == 0 && c.spin.is_none() {
                    continue;
                }
                let t = if c.wall { Dim } else { tone(c.tag) };
                match c.shape {
                    Shape::Seg(a, b) => self.line(a, b, t),
                    Shape::Circ(p) if c.rad < 14.0 => self.put(p, b'o', t),
                    Shape::Circ(p) => self.oval(p, c.rad, t),
                }
            }
        }
        for s in g.w.sensors.iter().filter(|s| want.contains(&s.tag) || g.skill == Some(s.tag)) {
            self.put(s.c, b'+', Tint);
        }
        game.t.draw(self, g);
        for f in &g.w.flip {
            let limp = game.limp[(f.side < 0.0) as usize] > 0.0;
            let t = if limp { Dim } else { High };
            if f.side > 0.0 {
                self.line(f.pivot, f.tip(), t);
            } else {
                // Rounded to cells on its own, the right side can come out a
                // character shorter or longer; draw it as a left one, reflected.
                let m = |p: V2| v(2.0 * MIDDLE - p.x, p.y);
                let sum = (2.0 * MIDDLE * self.s.x).round() as i32 - 1;
                self.stroke(m(f.pivot), m(f.tip()), t, Some(sum));
            }
        }
        // Plunger: drops as it is drawn back.
        self.put(v(501.0, 925.0 + g.charge * 26.0), b'=', if g.charge > 0.0 { High } else { Dim });
        for b in &g.w.balls {
            self.text(b.p, "()", if b.heat > 0.8 { Tint } else { High });
        }
        if paused {
            self.cells.fill(BLANK);
        }
    }

    pub fn put(&mut self, p: V2, ch: u8, t: Tone) {
        self.cell((p.x * self.s.x).floor() as i32, (p.y * self.s.y).floor() as i32, ch, t);
    }

    fn cell(&mut self, x: i32, y: i32, ch: u8, tone: Tone) {
        if x >= 0 && y >= 0 && x < self.cols as i32 && y < self.rows as i32 {
            self.cells[y as usize * self.cols + x as usize] = Cell { ch, tone };
        }
    }

    /// Text centred on a point.
    pub fn text(&mut self, p: V2, s: &str, t: Tone) {
        let x = (p.x * self.s.x - s.len() as f32 * 0.5).round() as i32;
        let y = (p.y * self.s.y).floor() as i32;
        for (i, ch) in s.bytes().enumerate() {
            self.cell(x + i as i32, y, ch, t);
        }
    }

    pub fn oval(&mut self, p: V2, r: f32, t: Tone) {
        let w = (r * 2.0 * self.s.x).round().max(2.0) as i32;
        let h = (r * 2.0 * self.s.y).round().max(1.0) as i32;
        let x = (p.x * self.s.x - w as f32 * 0.5).round() as i32;
        let y = (p.y * self.s.y - h as f32 * 0.5).round() as i32;
        for j in 0..h {
            let (l, m, e) = match (h, j) {
                (1, _) => (b'(', b' ', b')'),
                (_, 0) => (b'.', b'-', b'.'),
                (_, j) if j == h - 1 => (b'\'', b'-', b'\''),
                _ => (b'(', b' ', b')'),
            };
            for i in 0..w {
                self.cell(x + i, y + j, if i == 0 { l } else if i == w - 1 { e } else { m }, t);
            }
        }
    }

    /// A line in characters that follow its slope.
    pub fn line(&mut self, a: V2, b: V2, t: Tone) {
        self.stroke(a, b, t, None);
    }

    /// With `flip`, column x is drawn at `flip - x`, left for right.
    fn stroke(&mut self, a: V2, b: V2, t: Tone, flip: Option<i32>) {
        let col = |x: f32| flip.map_or(x as i32, |f| f - x as i32);
        let (a, b) = (v(a.x * self.s.x, a.y * self.s.y), v(b.x * self.s.x, b.y * self.s.y));
        let d = b - a;
        let steep = d.y.abs() >= d.x.abs() * 0.5;
        let lean = if (d.x * d.y > 0.0) != flip.is_some() { b'\\' } else { b'/' };
        // One character per row for steep lines, per column for shallow ones.
        let (lo, hi) = if steep { (a.y.min(b.y), a.y.max(b.y)) } else { (a.x.min(b.x), a.x.max(b.x)) };
        let (first, last) = if hi - lo < 1.0 {
            let k = ((lo + hi) * 0.5).floor();
            (k, k)
        } else {
            ((lo - 0.5).ceil(), (hi - 0.5).floor())
        };
        let mut k = first;
        while k <= last {
            let mid = k + 0.5;
            if steep {
                let u = ((mid - a.y) / d.y).clamp(0.0, 1.0);
                let ch = if d.x.abs() < d.y.abs() * 0.5 { b'|' } else { lean };
                self.cell(col((a.x + d.x * u).floor()), k as i32, ch, t);
            } else {
                let y = a.y + d.y * ((mid - a.x) / d.x).clamp(0.0, 1.0);
                let f = y - y.floor();
                let ch = if f < 0.3 { b'"' } else if f < 0.68 { b'-' } else { b'_' };
                self.cell(col(k), y.floor() as i32, ch, t);
            }
            k += 1.0;
        }
    }

    /// Escape codes for the cells that changed since the last call.
    pub fn flush(&mut self, left: u32) -> String {
        let full = self.shown.len() != self.cells.len();
        let mut o = String::new();
        let mut tone = None;
        for r in 0..self.rows {
            let mut at = usize::MAX;
            for c in 0..self.cols {
                let i = r * self.cols + c;
                let k = self.cells[i];
                if !full && self.shown[i] == k {
                    continue;
                }
                if at != c {
                    let _ = write!(o, "\x1b[{};{}H", r + 1, left as usize + c + 1);
                }
                if k.ch != b' ' && tone != Some(k.tone) {
                    tone = Some(k.tone);
                    let f = if k.tone == Tint { self.tint } else { GREY[k.tone as usize] };
                    let _ = write!(o, "\x1b[38;2;{};{};{}m", f >> 16, f >> 8 & 255, f & 255);
                }
                o.push(k.ch as char);
                at = c + 1;
            }
        }
        self.shown.clone_from(&self.cells);
        if o.is_empty() {
            return o;
        }
        // Synchronised, so a frame never shows half drawn.
        format!("\x1b[?2026h\x1b[0m{o}\x1b[0m\x1b[?2026l")
    }

    /// The whole frame as text, for saving.
    pub fn dump(&self) -> String {
        self.cells
            .chunks(self.cols)
            .map(|r| r.iter().map(|c| c.ch as char).collect::<String>().trim_end().to_string() + "\n")
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tables;

    #[test]
    fn lines_follow_their_slope() {
        let mut a = Ascii::new(48, 2.25);
        a.line(v(100.0, 100.0), v(150.0, 200.0), Mid);
        a.line(v(400.0, 100.0), v(350.0, 200.0), Mid);
        a.line(v(50.0, 300.0), v(50.0, 400.0), Mid);
        let d = a.dump();
        assert!(d.contains('\\') && d.contains('/') && d.contains('|'));
    }

    #[test]
    fn flippers_are_drawn_alike() {
        for rows in 30..80 {
            for (aspect, up) in [(2.0, false), (2.25, false), (2.1, true), (2.3, true)] {
                let mut g = Game::new(tables::make(1), 1);
                g.keys = [up; 2];
                g.update(0.2);
                let mut a = Ascii::new(rows, aspect);
                a.draw(&g, false);
                let n = a.cells.iter().filter(|c| c.tone == High).count();
                let sum = (2.0 * MIDDLE * a.s.x).round() as usize - 1;
                let mut seen = 0;
                for r in a.cells.chunks(a.cols).skip(rows * 4 / 5) {
                    for x in (0..=sum).filter(|&x| r[x].tone == High) {
                        let want = match r[x].ch {
                            b'/' => b'\\',
                            b'\\' => b'/',
                            c => c,
                        };
                        assert!(r[sum - x].ch == want && r[sum - x].tone == High, "{rows} rows");
                        seen += 1;
                    }
                }
                assert!(seen >= 6 && seen <= n);
            }
        }
    }
    #[test]
    fn every_table_is_quiet_ascii() {
        for i in 0..tables::COUNT {
            let mut g = Game::new(tables::make(i), 1);
            let mut a = Ascii::new(50, 2.25);
            for _ in 0..240 {
                g.bot(1.0 / 60.0);
                g.update(1.0 / 60.0);
            }
            a.draw(&g, false);
            assert!(a.cells.iter().all(|c| (32..127).contains(&c.ch)));
            let s = a.flush(0);
            assert!(!s.is_empty() && !s.contains("48;2"), "no background colours");
            assert!(a.flush(0).is_empty(), "an unchanged frame sends nothing");
        }
    }
}
