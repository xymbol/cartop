//! Where events come from: carscreen's socket, a recorded file, or a made-up drive. Each runs
//! on its own thread and sends parsed events down a channel.

use std::io::{BufRead, BufReader};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

/// What the UI hears from a source.
pub enum Input {
    Event(Value),
    /// The socket is not there or went away; the text says why.
    Waiting(String),
}

/// carscreen's default socket (libs/events in carscreen).
pub fn default_socket() -> PathBuf {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    runtime.join("carscreen").join("events.sock")
}

/// carobd's socket, where engine data from the OBD adapter arrives.
pub fn default_obd_socket() -> PathBuf {
    default_socket().with_file_name("obd.sock")
}

/// Connects to the socket, reading events; reconnects every 2 s while it is not there. A
/// `quiet` source (the OBD reader) never reports waiting: cartop works without it.
pub fn socket(path: PathBuf, tx: Sender<Input>, quiet: bool) {
    thread::spawn(move || {
        loop {
            match UnixStream::connect(&path) {
                Ok(stream) => {
                    for line in BufReader::new(stream).lines() {
                        let Ok(line) = line else { break };
                        if let Ok(v) = serde_json::from_str::<Value>(&line)
                            && tx.send(Input::Event(v)).is_err()
                        {
                            return;
                        }
                    }
                    let gone = if quiet {
                        Input::Event(serde_json::json!({"event": "obd", "state": "disconnected"}))
                    } else {
                        Input::Waiting("carscreen closed the socket".into())
                    };
                    if tx.send(gone).is_err() {
                        return;
                    }
                }
                Err(_) if quiet => {}
                Err(_) => {
                    let why = format!("waiting for carscreen on {}", path.display());
                    if tx.send(Input::Waiting(why)).is_err() {
                        return;
                    }
                }
            }
            thread::sleep(Duration::from_secs(2));
        }
    });
}

/// Plays a recorded events file (one JSON object per line) at its own pace, times `speed`,
/// over and over. Times are rewritten to now, so the UI sees fresh events.
pub fn replay(path: &Path, speed: f64, tx: Sender<Input>) -> anyhow::Result<()> {
    let text = std::fs::read_to_string(path)?;
    let events: Vec<Value> = text
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    anyhow::ensure!(!events.is_empty(), "{} holds no events", path.display());
    thread::spawn(move || {
        loop {
            let mut last: Option<f64> = None;
            for mut e in events.clone() {
                let t = e["t"].as_f64();
                if let (Some(t), Some(prev)) = (t, last) {
                    let wait = ((t - prev) / speed).clamp(0.0, 10.0);
                    thread::sleep(Duration::from_secs_f64(wait));
                }
                last = t.or(last);
                e["t"] = json!(now());
                if tx.send(Input::Event(e)).is_err() {
                    return;
                }
            }
            thread::sleep(Duration::from_secs(1));
        }
    });
    Ok(())
}

pub fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

/// A made-up drive around a block, for working without a car: speeds up, cruises, brakes,
/// stops at lights, once a second.
pub fn demo(tx: Sender<Input>) {
    thread::spawn(move || {
        let send = |v: Value| tx.send(Input::Event(v)).is_ok();
        let t = now();
        let hello = [
            json!({"event": "hello", "t": t, "version": "0.1.0", "source": "demo"}),
            json!({"event": "session", "t": t, "state": "running", "protocol": "carplay",
                   "car": {"name": "Demo car", "model": "Demo", "manufacturer": null},
                   "screen": {"width": 1060, "height": 480, "width_mm": 202, "height_mm": 92,
                              "max_fps": 30},
                   "right_hand_drive": false}),
            json!({"event": "night_mode", "t": t, "on": is_night()}),
        ];
        for v in hello {
            if !send(v) {
                return;
            }
        }
        // A plain loop: a heading that turns slowly, a speed that cycles every 90 s.
        let (mut lat, mut lon, mut heading) = (-34.6037_f64, -58.3816_f64, 84.0_f64);
        for second in 0u64.. {
            let phase = (second % 90) as f64;
            let kmh: f64 = match phase as u64 {
                0..=9 => 0.0,
                10..=24 => (phase - 10.0) * 4.0,
                25..=69 => 60.0 + 12.0 * ((phase - 25.0) / 7.0).sin(),
                70..=84 => (85.0 - phase) * 4.0,
                _ => 0.0,
            }
            .max(0.0);
            heading = (heading + if kmh > 0.0 { 1.5 } else { 0.0 }) % 360.0;
            let metres = kmh / 3.6;
            lat += metres * heading.to_radians().cos() / 111_320.0;
            lon += metres * heading.to_radians().sin() / (111_320.0 * lat.to_radians().cos());
            let t = now();
            let gear = if kmh > 0.0 { "D" } else { "P" };
            let fps = 29.0 + (second % 3) as f64 * 0.5;
            let events = [
                json!({"event": "location", "t": t, "source": "car", "fix": true,
                       "lat": lat, "lon": lon, "alt_m": 25.0 + (second % 40) as f64 / 10.0,
                       "speed_kmh": (kmh * 10.0).round() / 10.0, "course_deg": heading.round(),
                       "sats": 9, "hdop": 0.9, "utc": null, "nmea": []}),
                json!({"event": "vehicle", "t": t, "speed_kmh": ((kmh * 1.02) * 10.0).round() / 10.0,
                       "gear": gear, "nmea": ""}),
                json!({"event": "link", "t": t, "fps": fps,
                       "mbps": 4.0 + (kmh / 30.0), "rtt_ms": 3.0 + (second % 5) as f64}),
            ];
            for v in events {
                if !send(v) {
                    return;
                }
            }
            thread::sleep(Duration::from_secs(1));
        }
    });
}

/// Night between 20:00 and 07:00 local time, for the demo only.
fn is_night() -> bool {
    let out = std::process::Command::new("date").arg("+%H").output();
    let hour: u32 = out
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(12);
    !(7..20).contains(&hour)
}
