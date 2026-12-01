//! cartop: a car monitor for the terminal, fed by carscreen's events socket.

mod laptop;
mod source;
mod state;
mod theme;
mod ui;
mod units;

use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind};

use source::Input;
use state::State;

const USAGE: &str = "\
usage: cartop [--socket PATH | --replay FILE [--speed N] | --demo]

  --socket PATH   carscreen's events socket (default $XDG_RUNTIME_DIR/carscreen/events.sock)
  --replay FILE   play a recorded events file (one JSON object per line), looping
  --speed N       replay N times faster (default 1)
  --demo          a made-up drive, for trying cartop without a car";

enum Mode {
    Socket(PathBuf),
    Replay(PathBuf, f64),
    Demo,
}

fn parse_args() -> Result<Mode> {
    let mut args = std::env::args().skip(1);
    let mut mode = None;
    let mut speed = 1.0;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--socket" => mode = Some(Mode::Socket(args.next().unwrap_or_default().into())),
            "--replay" => mode = Some(Mode::Replay(args.next().unwrap_or_default().into(), 1.0)),
            "--speed" => speed = args.next().and_then(|s| s.parse().ok()).unwrap_or(1.0),
            "--demo" => mode = Some(Mode::Demo),
            "-h" | "--help" => {
                println!("{USAGE}");
                std::process::exit(0);
            }
            other => bail!("unknown argument {other}\n{USAGE}"),
        }
    }
    Ok(match mode {
        Some(Mode::Replay(path, _)) => Mode::Replay(path, speed),
        Some(m) => m,
        None => Mode::Socket(source::default_socket()),
    })
}

/// Seconds east of UTC, read once.
pub fn utc_offset() -> i64 {
    static OFFSET: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    *OFFSET.get_or_init(|| {
        let out = std::process::Command::new("date").arg("+%z").output();
        let z = out
            .ok()
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .unwrap_or_default();
        let z = z.trim();
        if z.len() != 5 {
            return 0;
        }
        let sign = if z.starts_with('-') { -1 } else { 1 };
        let h: i64 = z[1..3].parse().unwrap_or(0);
        let m: i64 = z[3..5].parse().unwrap_or(0);
        sign * (h * 3600 + m * 60)
    })
}

fn clock() -> String {
    std::process::Command::new("date")
        .arg("+%H:%M")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_owned())
        .unwrap_or_default()
}

fn main() -> Result<()> {
    let mode = parse_args()?;
    let (tx, rx) = mpsc::channel();
    match mode {
        Mode::Socket(path) => {
            source::socket(path, tx.clone(), false);
            source::socket(source::default_obd_socket(), tx, true);
        }
        Mode::Replay(path, speed) => source::replay(&path, speed, tx)?,
        Mode::Demo => source::demo(tx),
    }

    let mut terminal = ratatui::init();
    let mut state = State {
        units: units::Units::load(),
        ..State::default()
    };
    let mut laptop = laptop::read();
    let mut time = clock();
    let mut slow_tick = Instant::now();
    let theme_file = theme_file();
    let mut theme_stamp = modified(&theme_file);
    // When the theme changes, foot swaps its palette but ratatui only resends changed cells, so
    // text keeps the old colours until it changes. Repaint everything for a few seconds after a
    // theme change, since the terminal gets its new palette partway through the switch.
    let mut repaint_until: Option<Instant> = None;
    let mut last_repaint = Instant::now();
    let result = loop {
        while let Ok(input) = rx.try_recv() {
            match input {
                Input::Event(e) => state.apply(&e),
                Input::Waiting(why) => {
                    if state.waiting.as_deref() != Some(why.as_str()) {
                        state.note(source::now(), why.clone());
                    }
                    state.car = None;
                    state.waiting = Some(why);
                }
            }
        }
        if slow_tick.elapsed() >= Duration::from_secs(2) {
            laptop = laptop::read();
            time = clock();
            slow_tick = Instant::now();
        }
        let stamp = modified(&theme_file);
        if stamp != theme_stamp {
            theme_stamp = stamp;
            theme::reload();
            repaint_until = Some(Instant::now() + Duration::from_secs(4));
        }
        if let Some(until) = repaint_until {
            if Instant::now() > until {
                repaint_until = None;
            } else if last_repaint.elapsed() >= Duration::from_millis(500) {
                let _ = terminal.clear();
                last_repaint = Instant::now();
            }
        }
        let now = source::now();
        if let Err(e) = terminal.draw(|f| ui::draw(f, &state, &laptop, now, &time)) {
            break Err(e.into());
        }
        match event::poll(Duration::from_millis(250)) {
            Ok(true) => {
                if let Ok(Event::Key(key)) = event::read()
                    && key.kind == KeyEventKind::Press
                {
                    match key.code {
                        KeyCode::Char('q') => break Ok(()),
                        KeyCode::Char('?') => state.help = !state.help,
                        // Esc only closes the keys overlay, as in gauges and carview; it never quits.
                        KeyCode::Esc => state.help = false,
                        KeyCode::Char('u') => {
                            state.units = state.units.toggled();
                            state.units.save();
                        }
                        KeyCode::Char('r') => {
                            state.trip = Default::default();
                            state.trip.started = Some(now);
                            state.speeds.clear();
                        }
                        _ => {}
                    }
                }
            }
            Ok(false) => {}
            Err(e) => break Err(e.into()),
        }
    };
    ratatui::restore();
    result
}

/// Omarchy's current theme name; it changes on every theme switch.
fn theme_file() -> std::path::PathBuf {
    let state = std::env::var_os("XDG_STATE_HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
                .join(".local/state")
        });
    state.join("omarchy/current/theme.name")
}

fn modified(path: &std::path::Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}
