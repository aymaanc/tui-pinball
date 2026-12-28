//! Raw terminal mode, input decoding and guaranteed restoration.
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

static SAVED: Mutex<Option<libc::termios>> = Mutex::new(None);
pub static QUIT: AtomicBool = AtomicBool::new(false);
pub static RESIZED: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Key {
    Char(char),
    LShift,
    RShift,
    Left,
    Right,
    Up,
    Down,
    Enter,
    Esc,
    F3,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ev {
    Down(Key),
    Repeat(Key),
    Up(Key),
    Focus(bool),
    /// Primary device attributes: every terminal answers this one.
    Attrs,
    /// Keyboard protocol flags in force.
    Keys(u32),
    CtrlC,
}

extern "C" fn on_signal(sig: libc::c_int) {
    if sig == libc::SIGWINCH {
        RESIZED.store(true, Ordering::Relaxed);
    } else {
        QUIT.store(true, Ordering::Relaxed);
    }
}

pub fn write_all(b: &[u8]) {
    let mut o = std::io::stdout().lock();
    let _ = o.write_all(b);
    let _ = o.flush();
}

pub struct Term;

impl Term {
    pub fn enter() -> Result<Term, String> {
        unsafe {
            if libc::isatty(0) == 0 || libc::isatty(1) == 0 {
                return Err("tui-pinball needs to run in an interactive terminal.".into());
            }
            let mut t: libc::termios = std::mem::zeroed();
            if libc::tcgetattr(0, &mut t) != 0 {
                return Err("could not read terminal settings".into());
            }
            *SAVED.lock().unwrap() = Some(t);
            libc::cfmakeraw(&mut t);
            t.c_cc[libc::VMIN] = 0;
            t.c_cc[libc::VTIME] = 0;
            libc::tcsetattr(0, libc::TCSANOW, &t);
            let h = on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t;
            for s in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP, libc::SIGWINCH] {
                libc::signal(s, h);
            }
        }
        let old = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |i| {
            restore();
            old(i);
        }));
        // Neutral window title, alternate screen, hidden cursor, no wrap, focus events, then keyboard
        // flags 1|2|8: disambiguate, report releases, report every key as an escape.
        write_all(b"\x1b[22;0t\x1b]2;~\x07\x1b[?1049h\x1b[?25l\x1b[?7l\x1b[?1004h\x1b[>11u\x1b[2J");
        Ok(Term)
    }
}

impl Drop for Term {
    fn drop(&mut self) {
        restore();
    }
}

pub fn restore() {
    let saved = SAVED.lock().ok().and_then(|mut s| s.take());
    if let Some(t) = saved {
        write_all(b"\x1b[<u\x1b[?1004l\x1b[?7h\x1b[?25h\x1b[?1049l\x1b[23;0t");
        unsafe {
            libc::tcsetattr(0, libc::TCSAFLUSH, &t);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub cols: u32,
    pub rows: u32,
    pub cw: u32,
    pub ch: u32,
}

pub fn size() -> Size {
    unsafe {
        let mut w: libc::winsize = std::mem::zeroed();
        libc::ioctl(1, libc::TIOCGWINSZ, &mut w);
        let (c, r) = (w.ws_col.max(1) as u32, w.ws_row.max(1) as u32);
        Size { cols: c, rows: r, cw: w.ws_xpixel as u32 / c, ch: w.ws_ypixel as u32 / r }
    }
}

/// Wait up to `ms` for input, then drain whatever is available.
pub fn read_input(ms: i32, buf: &mut Vec<u8>) {
    unsafe {
        let mut p = libc::pollfd { fd: 0, events: libc::POLLIN, revents: 0 };
        if libc::poll(&mut p, 1, ms) <= 0 {
            return;
        }
        if p.revents & (libc::POLLHUP | libc::POLLERR) != 0 {
            QUIT.store(true, Ordering::Relaxed);
        }
        let mut b = [0u8; 4096];
        loop {
            let n = libc::read(0, b.as_mut_ptr() as *mut _, b.len());
            if n <= 0 {
                break;
            }
            buf.extend_from_slice(&b[..n as usize]);
        }
    }
}

/// Decode complete sequences from `buf`, leaving any partial tail for next time.
pub fn parse(buf: &mut Vec<u8>, out: &mut Vec<Ev>) {
    let mut i = 0;
    while i < buf.len() {
        let b = &buf[i..];
        if b[0] != 0x1b {
            // Only seen when the terminal ignored the keyboard protocol.
            if b[0] == 3 {
                out.push(Ev::CtrlC);
            }
            i += 1;
            continue;
        }
        if b.len() < 2 {
            break;
        }
        match b[1] {
            b'[' => {
                let Some(n) = b[2..].iter().position(|c| (0x40..=0x7e).contains(c)) else { break };
                let body = std::str::from_utf8(&b[2..2 + n]).unwrap_or("");
                csi(body, b[2 + n], out);
                i += n + 3;
            }
            b'_' => {
                let Some(n) = b.windows(2).position(|w| w == b"\x1b\\") else { break };
                i += n + 2;
            }
            _ => i += 2,
        }
    }
    buf.drain(..i);
}

fn csi(body: &str, last: u8, out: &mut Vec<Ev>) {
    if body.starts_with('?') {
        if last == b'c' {
            out.push(Ev::Attrs);
        } else if last == b'u' {
            out.push(Ev::Keys(body[1..].parse().unwrap_or(0)));
        }
        return;
    }
    let mut parts = body.split(';');
    let code: u32 =
        parts.next().and_then(|p| p.split(':').next()).and_then(|p| p.parse().ok()).unwrap_or(1);
    let mut m = parts.next().unwrap_or("1").split(':');
    let mods = m.next().and_then(|p| p.parse::<u32>().ok()).unwrap_or(1).saturating_sub(1);
    let kind = m.next().and_then(|p| p.parse::<u32>().ok()).unwrap_or(1);
    let key = match last {
        b'I' => return out.push(Ev::Focus(true)),
        b'O' => return out.push(Ev::Focus(false)),
        b'A' => Key::Up,
        b'B' => Key::Down,
        b'C' => Key::Right,
        b'D' => Key::Left,
        b'~' if code == 13 => Key::F3,
        b'u' => match code {
            57441 => Key::LShift,
            57447 => Key::RShift,
            13 | 57414 => Key::Enter,
            27 => Key::Esc,
            99 if mods & 4 != 0 => {
                if kind == 1 {
                    out.push(Ev::CtrlC);
                }
                return;
            }
            c => match char::from_u32(c) {
                Some(ch) => Key::Char(ch.to_ascii_lowercase()),
                None => return,
            },
        },
        _ => return,
    };
    out.push(match kind {
        2 => Ev::Repeat(key),
        3 => Ev::Up(key),
        _ => Ev::Down(key),
    });
}

/// Flippers need key releases, so insist on the keyboard protocol.
pub fn probe_keys() -> Result<(), String> {
    const NEED: &str = "this terminal does not report key releases, which the flippers need.\n\
        Use kitty, or another terminal with the kitty keyboard protocol (and not tmux).";
    write_all(b"\x1b[?u\x1b[c");
    let (mut buf, mut evs) = (vec![], vec![]);
    let end = Instant::now() + Duration::from_millis(1500);
    while Instant::now() < end {
        read_input(50, &mut buf);
        parse(&mut buf, &mut evs);
        for e in evs.drain(..) {
            match e {
                Ev::Keys(f) if f & 2 != 0 => return Ok(()),
                Ev::Attrs => return Err(NEED.into()),
                _ => {}
            }
        }
    }
    Err(NEED.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ev(s: &str) -> Vec<Ev> {
        let mut b = s.as_bytes().to_vec();
        let mut o = vec![];
        parse(&mut b, &mut o);
        o
    }
    #[test]
    fn keys() {
        assert_eq!(ev("\x1b[57441;2u"), [Ev::Down(Key::LShift)]);
        assert_eq!(ev("\x1b[57447;1:3u"), [Ev::Up(Key::RShift)]);
        assert_eq!(ev("\x1b[122;2:2u"), [Ev::Repeat(Key::Char('z'))]);
        assert_eq!(ev("\x1b[1;1:3D\x1b[A"), [Ev::Up(Key::Left), Ev::Down(Key::Up)]);
        assert_eq!(ev("\x1b[99;5u"), [Ev::CtrlC]);
        assert_eq!(ev("\x1b[I\x1b[O"), [Ev::Focus(true), Ev::Focus(false)]);
    }
    #[test]
    fn replies_and_partials() {
        assert_eq!(ev("\x1b_Gi=7;OK\x1b\\\x1b[?11u\x1b[?62c"), [Ev::Keys(11), Ev::Attrs]);
        let mut b = b"\x1b[5744".to_vec();
        let mut o = vec![];
        parse(&mut b, &mut o);
        assert!(o.is_empty());
        b.extend_from_slice(b"1u");
        parse(&mut b, &mut o);
        assert_eq!(o, [Ev::Down(Key::LShift)]);
        assert!(b.is_empty());
    }
}
