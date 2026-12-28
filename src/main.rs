mod ascii;
mod audio;
mod hud;
mod kit;
mod physics;
mod scores;
mod table;
mod tables;
mod term;

use physics::v;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use table::{commas, Game};
use term::{Ev, Key};

/// Logical table size; everything is drawn and simulated in these units.
pub const W: f32 = 540.0;
pub const H: f32 = 960.0;

const HELP: &str = "tui-pinball - six quiet ASCII tables

  tui-pinball                              play
  tui-pinball --table NAME                 start on one table
  tui-pinball --mute                       start without sound
  tui-pinball --simulate NAME|all [GAMES]  play games without a display
  tui-pinball --screenshot NAME FILE [SECONDS]
                                           save a frame as text
  tui-pinball --bench SECONDS              self-play, then print frame timings

Tables: low-water, escapement, signal-box, gather, mycelium,
        coin-op";

fn find(name: &str) -> Result<usize, String> {
    (0..tables::COUNT)
        .find(|&i| tables::make(i).meta().key == name)
        .ok_or_else(|| format!("no table called '{name}'. Try --help."))
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if let Err(e) = run(&a) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn run(a: &[String]) -> Result<(), String> {
    let (mut start, mut mute, mut bench) = (None, false, None);
    let mut it = a.iter();
    while let Some(x) = it.next() {
        let mut next = |what: &str| it.next().cloned().ok_or(format!("{x} needs {what}"));
        match x.as_str() {
            "--help" | "-h" => {
                println!("{HELP}");
                return Ok(());
            }
            "--mute" => mute = true,
            "--table" => start = Some(find(&next("a table name")?)?),
            "--bench" => {
                bench = Some(next("a number of seconds")?.parse::<f32>().map_err(|_| "--bench needs a number")?)
            }
            "--simulate" => {
                let n = next("a table name or 'all'")?;
                let games = it.next().and_then(|g| g.parse().ok()).unwrap_or(100);
                return simulate(&n, games);
            }
            "--screenshot" => {
                let i = find(&next("a table name")?)?;
                let f = next("a file name")?;
                let secs = it.next().and_then(|g| g.parse().ok()).unwrap_or(6.0);
                return screenshot(i, &f, secs);
            }
            _ => return Err(format!("unknown option {x}. Try --help.")),
        }
    }
    play(start, mute, bench)
}

fn simulate(name: &str, games: u32) -> Result<(), String> {
    let list: Vec<usize> = if name == "all" { (0..tables::COUNT).collect() } else { vec![find(name)?] };
    let mut bad = false;
    for i in list {
        let (mut scores, mut time, mut multis, mut with, mut jacks, mut rescues, mut balls) =
            (vec![], 0.0, 0, 0, 0, 0, 0);
        let (mut escaped, mut unfinished) = (0, 0);
        let mut tally = [0u32; 256];
        let mut kit = [0u32; 3];
        let (mut started, mut won, mut finales) = ([0u32; 4], [0u32; 4], 0);
        for s in 0..games {
            let mut g = Game::new(tables::make(i), s + 1);
            let dt = 1.0 / 60.0;
            while !g.g.over && g.g.t < 1800.0 {
                g.bot(dt);
                g.update(dt);
                for b in &g.g.w.balls {
                    let ok = b.p.x > 18.0 && b.p.x < 522.0 && b.p.y > 15.0 && b.v.len().is_finite();
                    if !ok {
                        escaped += 1;
                        eprintln!("  escape: game {s} t {:.1} at {:?} v {:?}", g.g.t, b.p, b.v);
                        g.g.over = true;
                        break;
                    }
                }
            }
            unfinished += (g.g.t >= 1800.0) as u32;
            scores.push(g.g.score);
            time += g.g.t;
            multis += g.g.multis;
            with += (g.g.multis > 0) as u32;
            jacks += g.g.jackpots;
            rescues += g.g.rescues;
            balls += g.g.ball_no;
            finales += g.g.finales;
            for (t, n) in kit.iter_mut().zip(g.kit.tally()) {
                *t += n;
            }
            for k in 0..4 {
                started[k] += g.g.started[k];
                won[k] += g.g.won[k];
            }
            for (t, n) in tally.iter_mut().zip(g.g.tally) {
                *t += n;
            }
        }
        scores.sort();
        let n = games.max(1) as f32;
        println!(
            "{:<11} {:>4} games  {:>5.1} s/ball  median {:>9}  best {:>10}  multiball in {:>3.0}% of games ({:.1}/game)  jackpots {:.1}/game  rescues {:.2}/min  escaped {escaped}  unfinished {unfinished}",
            tables::make(i).meta().key,
            games,
            time / balls.max(1) as f32,
            commas(scores.get(scores.len() / 2).copied().unwrap_or(0)),
            commas(scores.last().copied().unwrap_or(0)),
            with as f32 / n * 100.0,
            multis as f32 / n,
            jacks as f32 / n,
            rescues as f32 / (time / 60.0).max(0.1),
        );
        let hits: Vec<String> = (100..256)
            .filter(|&t| tally[t] > 0)
            .map(|t| format!("{t}:{:.1}", tally[t] as f32 / n))
            .collect();
        let per = |a: [u32; 4]| a.map(|x| format!("{:.1}", x as f32 / n)).join(" ");
        println!("            words, clears, catches per game {:?}", kit.map(|x| x as f32 / n));
        println!("            modes started {}  beaten {}  finales {finales}", per(started), per(won));
        println!("            hits per game by tag  {}", hits.join(" "));
        bad |= escaped + unfinished > 0 || multis == 0;
    }
    if bad { Err("simulation found problems".into()) } else { Ok(()) }
}

fn screenshot(i: usize, file: &str, secs: f32) -> Result<(), String> {
    let mut g = Game::new(tables::make(i), 5);
    for _ in 0..(secs * 60.0) as u32 {
        g.bot(1.0 / 60.0);
        g.update(1.0 / 60.0);
    }
    let mut a = ascii::Ascii::new(53, 2.25);
    a.draw(&g, false);
    std::fs::write(file, a.dump()).map_err(|e| format!("{file}: {e}"))
}

struct Layout {
    view: ascii::Ascii,
    col: u32,
    hud: u32,
    rows: u32,
}

fn layout() -> Option<Layout> {
    let s = term::size();
    let side = hud::WIDTH as u32 + 4;
    // Some terminals do not report cell sizes; 1:2 is typical.
    let aspect = if s.cw > 0 && s.ch > 0 { s.ch as f32 / s.cw as f32 } else { 2.0 };
    let room = s.cols.saturating_sub(side) as f32;
    let rows = (s.rows as f32).min(room / aspect * H / W).min(110.0) as usize;
    if rows < 30 {
        return None;
    }
    let view = ascii::Ascii::new(rows, aspect);
    let cols = view.cols as u32;
    let col = s.cols.saturating_sub(cols + side) / 2;
    Some(Layout { view, col, hud: col + cols + 3, rows: s.rows })
}

fn play(start: Option<usize>, mute: bool, bench: Option<f32>) -> Result<(), String> {
    let mut audio = audio::Audio::open();
    audio.muted = mute;
    let dir = scores::dir();
    let mut seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |d| d.subsec_nanos() ^ d.as_secs() as u32);

    let t = term::Term::enter()?;
    term::probe_keys()?;
    let mut hud = hud::Hud::default();
    let mut lay = layout();
    let mut sel = start.unwrap_or(0);
    let mut menu = start.is_none();
    let mut game = Game::new(tables::make(sel), seed);
    let (mut paused, mut stats) = (false, false);
    let mut rank: Option<Option<usize>> = None;
    // Re-read when the table or the list changes, not every frame.
    let mut best = (usize::MAX, false, vec![]);
    let (mut buf, mut evs) = (vec![], vec![]);
    let frame = Duration::from_nanos(16_666_667);
    let begin = Instant::now();
    let (mut last, mut next) = (begin, begin + frame);
    // Timings: smoothed work and frame rate, worst frame, frames shown.
    let (mut work, mut fps, mut worst, mut shown, mut total) = (0.0f32, 60.0f32, 0.0f32, 0u32, 0.0f64);
    let mut last_shown = begin;

    'main: loop {
        let now = Instant::now();
        let dt = (now - last).as_secs_f32().min(0.05);
        last = now;
        if term::QUIT.load(Ordering::Relaxed) || bench.is_some_and(|b| begin.elapsed().as_secs_f32() > b) {
            break;
        }
        if term::RESIZED.swap(false, Ordering::Relaxed) {
            lay = layout();
            term::write_all(b"\x1b[0m\x1b[2J");
            hud.invalidate();
        }

        for e in evs.drain(..) {
            let fresh = matches!(e, Ev::Down(_));
            match e {
                Ev::CtrlC => break 'main,
                Ev::Focus(false) => {
                    game.flip(0, false);
                    game.flip(1, false);
                    game.g.charging = false;
                    game.g.charge = 0.0;
                    if !menu && !game.g.over && bench.is_none() {
                        paused = true;
                    }
                }
                Ev::Up(k) if !menu => match k {
                    Key::LShift | Key::Char('z') => game.flip(0, false),
                    Key::RShift | Key::Char('/') => game.flip(1, false),
                    Key::Char(' ') => game.plunge(false),
                    _ => {}
                },
                Ev::Down(k) | Ev::Repeat(k) => match k {
                    Key::Char('q') if fresh => break 'main,
                    Key::Char('m') if fresh => audio.muted = !audio.muted,
                    Key::F3 if fresh => stats = !stats,
                    _ if menu => match k {
                        Key::Up | Key::Left | Key::Down | Key::Right => {
                            let d = if matches!(k, Key::Up | Key::Left) { tables::COUNT - 1 } else { 1 };
                            sel = (sel + d) % tables::COUNT;
                            seed = seed.wrapping_add(1);
                            game = Game::new(tables::make(sel), seed);
                        }
                        Key::Enter | Key::Char(' ') if fresh => {
                            seed = seed.wrapping_add(1);
                            game = Game::new(tables::make(sel), seed);
                            menu = false;
                            paused = false;
                            rank = None;
                        }
                        Key::Esc if fresh => break 'main,
                        _ => {}
                    },
                    _ if !fresh => {}
                    Key::Esc => {
                        menu = true;
                        paused = false;
                        seed = seed.wrapping_add(1);
                        game = Game::new(tables::make(sel), seed);
                    }
                    Key::Char('p') => paused = !paused && !game.g.over,
                    Key::Enter if game.g.over => {
                        seed = seed.wrapping_add(1);
                        game = Game::new(tables::make(sel), seed);
                        rank = None;
                    }
                    _ if paused => {}
                    Key::LShift | Key::Char('z') => game.flip(0, true),
                    Key::RShift | Key::Char('/') => game.flip(1, true),
                    Key::Char(' ') => game.plunge(true),
                    Key::Char('s') => game.action(),
                    Key::Left => game.nudge(v(-1.0, -0.25)),
                    Key::Right => game.nudge(v(1.0, -0.25)),
                    Key::Up => game.nudge(v(0.0, -1.0)),
                    _ => {}
                },
                _ => {}
            }
        }

        #[cfg(debug_assertions)]
        if std::env::var_os("TUI_PINBALL_PANIC").is_some() && begin.elapsed().as_secs() > 1 {
            panic!("requested by TUI_PINBALL_PANIC");
        }

        // The menu shows a still table.
        if !paused && !menu {
            if bench.is_some() {
                game.bot(dt);
            }
            game.update(dt);
        }
        if menu {
            game.g.voices.clear();
        }
        audio.play(&mut game.g.voices);
        if !menu && game.g.over && rank.is_none() {
            let key = game.t.meta().key;
            rank = Some(if bench.is_some() { None } else { scores::record(&dir, key, game.g.score) });
        }

        match &mut lay {
            Some(l) => {
                l.view.draw(&game, paused);
                term::write_all(l.view.flush(l.col).as_bytes());
                shown += 1;
                fps += (1.0 / last_shown.elapsed().as_secs_f32().max(1e-4) - fps) * 0.05;
                last_shown = Instant::now();
                if (best.0, best.1) != (sel, rank.is_some()) {
                    best = (sel, rank.is_some(), scores::load(&dir, game.t.meta().key));
                }
                panel(&mut hud, &game, menu, sel, &best.2, rank, &audio, paused);
                if stats {
                    hud.gap();
                    hud.put(format!("{fps:>5.1} fps  work {work:>4.1} ms"), ascii::GREY[0]);
                    hud.put(format!("worst {worst:.1} ms"), ascii::GREY[0]);
                }
                let s = hud.flush(l.hud, l.rows);
                if !s.is_empty() {
                    term::write_all(s.as_bytes());
                }
            }
            None => {
                hud.invalidate();
                term::write_all(b"\x1b[H\x1b[0mPlease enlarge the window\r\n(P pauses, Q quits)");
                paused |= !menu && !game.g.over;
            }
        }

        let ms = now.elapsed().as_secs_f32() * 1e3;
        work += (ms - work) * 0.05;
        if begin.elapsed().as_secs_f32() > 1.0 {
            worst = worst.max(ms);
        }
        total += ms as f64;

        loop {
            let left = next.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            term::read_input(left.as_micros().div_ceil(1000) as i32, &mut buf);
            term::parse(&mut buf, &mut evs);
        }
        next += frame;
        // After a hiccup, start a new schedule instead of rushing to catch up.
        if next < Instant::now() {
            next = Instant::now() + frame;
        }
    }
    drop(t);
    if bench.is_some() {
        let secs = begin.elapsed().as_secs_f32();
        println!(
            "{shown} frames in {secs:.1} s ({:.1} fps), average work {:.2} ms, worst {worst:.2} ms, sound {}",
            shown as f32 / secs,
            total / shown.max(1) as f64,
            if audio.working() { "on" } else { "unavailable" }
        );
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn panel(
    h: &mut hud::Hud,
    game: &Game,
    menu: bool,
    sel: usize,
    best: &[u64],
    rank: Option<Option<usize>>,
    audio: &audio::Audio,
    paused: bool,
) {
    let [dim, mid, high] = ascii::GREY;
    let (g, m) = (&game.g, game.t.meta());
    h.gap();
    if menu {
        for i in 0..tables::COUNT {
            let name = tables::make(i).meta().name.to_lowercase();
            let on = i == sel;
            h.put(format!("{} {name}", if on { ">" } else { " " }), if on { high } else { dim });
        }
        h.gap();
        for l in m.how {
            h.put(*l, mid);
        }
        h.gap();
        for (i, s) in best.iter().enumerate() {
            h.put(format!("{} {:>12}", i + 1, commas(*s)), dim);
        }
        h.gap();
        h.put("up/down, enter, q", dim);
        return;
    }
    h.put(m.name.to_lowercase(), dim);
    h.put(commas(g.score), high);
    let extra = if g.extra > 0 { " +1" } else { "" };
    let double = if g.double > 0.0 { format!("  double {:.0}", g.double) } else { String::new() };
    h.put(format!("ball {}/3{extra}  x{}{double}", g.ball_no, g.mult), dim);
    h.gap();
    let state = if paused {
        "paused, p to resume"
    } else if g.tilted {
        "tilt"
    } else if g.msg_t > 0.0 || g.over {
        &g.msg
    } else if g.waiting() && !g.over {
        "hold space, release"
    } else if g.save > 0.0 {
        "ball save"
    } else {
        ""
    };
    h.put(state, mid);
    h.gap();
    if g.over {
        for (i, s) in best.iter().enumerate() {
            h.put(format!("{} {:>12}", i + 1, commas(*s)), if rank.flatten() == Some(i) { high } else { dim });
        }
        h.gap();
        h.put("enter again, esc tables", dim);
        return;
    }
    if g.finale > 0.0 {
        h.put(format!("{} {:.0}", game.t.finale(), g.finale), m.tint);
        h.put("everything scores", mid);
    } else if let Some(r) = &g.mode {
        let k = &game.t.modes()[r.id];
        h.put(format!("{} {:.0}", k.name, r.left), m.tint);
        h.put(format!("{} {}/{}", k.hint, r.hits, k.goal), mid);
    } else {
        h.put("no mode running", dim);
        h.put(if g.skill.is_some() { "skill shot marked" } else { "" }, mid);
    }
    h.gap();
    for (i, k) in game.t.modes().iter().enumerate() {
        let on = g.beaten[i];
        h.put(format!("{} {}", if on { "x" } else { "-" }, k.name), if on { mid } else { dim });
    }
    h.gap();
    for (s, on) in game.t.status(g).into_iter().chain(game.kit.status()) {
        h.put(format!("{} {}", if on { "*" } else { " " }, s.to_lowercase()), if on { mid } else { dim });
    }
    h.gap();
    for l in m.how {
        h.put(*l, dim);
    }
    h.gap();
    h.put("shift or z /    space", dim);
    h.put("arrows nudge    p pause", dim);
    let snd = if !audio.working() { "no sound" } else if audio.muted { "m unmute" } else { "m mute" };
    h.put(format!("{snd:<16}esc back"), dim);
}
