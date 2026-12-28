//! Text panel beside the table. Only lines that changed are sent.
use std::fmt::Write;

pub const WIDTH: usize = 28;

#[derive(Clone, PartialEq, Default)]
pub struct Line {
    pub text: String,
    pub fg: u32,
}

#[derive(Default)]
pub struct Hud {
    shown: Vec<Line>,
    pub lines: Vec<Line>,
}

impl Hud {
    pub fn put(&mut self, text: impl Into<String>, fg: u32) {
        self.lines.push(Line { text: text.into(), fg });
    }
    pub fn gap(&mut self) {
        self.lines.push(Line::default());
    }
    pub fn invalidate(&mut self) {
        self.shown.clear();
    }

    pub fn flush(&mut self, col: u32, rows: u32) -> String {
        let mut o = String::new();
        self.lines.truncate(rows as usize);
        let n = self.lines.len().max(self.shown.len()).min(rows as usize);
        self.lines.resize(n, Line::default());
        self.shown.resize(n, Line { text: "\u{1}".into(), ..Default::default() });
        let dirty: Vec<bool> = (0..n).map(|i| self.lines[i] != self.shown[i]).collect();
        for i in (0..n).filter(|&i| dirty[i]) {
            let _ = write!(o, "\x1b[{};{}H\x1b[0m\x1b[{}X", i + 1, col + 1, WIDTH);
        }
        for i in (0..n).filter(|&i| dirty[i]) {
            let l = &self.lines[i];
            if l.text.is_empty() {
                continue;
            }
            let _ = write!(
                o,
                "\x1b[{};{}H\x1b[0;38;2;{};{};{}m",
                i + 1,
                col + 1,
                l.fg >> 16 & 255,
                l.fg >> 8 & 255,
                l.fg & 255
            );
            o.extend(l.text.chars().take(WIDTH));
        }
        if !o.is_empty() {
            o.push_str("\x1b[0m");
        }
        self.shown = std::mem::take(&mut self.lines);
        o
    }
}
