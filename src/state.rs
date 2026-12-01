//! What cartop knows, built from events.

use std::collections::VecDeque;

use serde_json::Value;

/// Seconds of history the sparklines keep.
pub const HISTORY: usize = 300;
/// After this long without a location, the position is shown as stale.
pub const STALE_AFTER: f64 = 5.0;

#[derive(Debug, Default, Clone)]
pub struct Car {
    pub name: String,
    pub protocol: String,
    pub width: u64,
    pub height: u64,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct Fix {
    pub fix: bool,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    pub alt_m: Option<f64>,
    pub speed_kmh: Option<f64>,
    pub course_deg: Option<f64>,
    pub sats: Option<u64>,
    pub hdop: Option<f64>,
    pub t: f64,
}

#[derive(Debug, Default)]
pub struct Trip {
    pub started: Option<f64>,
    pub metres: f64,
    pub max_kmh: f64,
    last: Option<(f64, f64, f64)>,
}

#[derive(Debug, Default)]
pub struct State {
    /// `None` until a session event; `Some` while running.
    pub car: Option<Car>,
    pub waiting: Option<String>,
    pub source: String,
    pub night: Option<bool>,
    pub fix: Option<Fix>,
    pub vehicle_kmh: Option<f64>,
    pub gear: Option<String>,
    pub fps: Option<f64>,
    pub mbps: Option<f64>,
    pub rtt_ms: Option<f64>,
    pub trip: Trip,
    pub speeds: VecDeque<u64>,
    pub bitrates: VecDeque<u64>,
    /// Changes worth a line, newest last: (time, text).
    pub log: VecDeque<(f64, String)>,
    pub units: crate::units::Units,
    /// The keys overlay is open.
    pub help: bool,
    /// The OBD adapter while carobd is connected to one.
    pub obd: Option<String>,
    /// carobd's latest engine values: rpm, coolant_c, oil_c, load_pct, battery_v, fuel_pct...
    pub engine: serde_json::Map<String, Value>,
}

/// Lines the change log keeps.
pub const LOG_LINES: usize = 50;

fn push(history: &mut VecDeque<u64>, v: u64) {
    if history.len() == HISTORY {
        history.pop_front();
    }
    history.push_back(v);
}

/// Distance in metres between two points, on a round Earth.
pub fn haversine(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let r = 6_371_000.0;
    let (p1, p2) = (lat1.to_radians(), lat2.to_radians());
    let dp = p2 - p1;
    let dl = (lon2 - lon1).to_radians();
    let a = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * r * a.sqrt().asin()
}

/// Compass point for a course, in sixteenths.
pub fn compass(deg: f64) -> &'static str {
    const POINTS: [&str; 16] = [
        "N", "NNE", "NE", "ENE", "E", "ESE", "SE", "SSE", "S", "SSW", "SW", "WSW", "W", "WNW",
        "NW", "NNW",
    ];
    POINTS[(((deg.rem_euclid(360.0) + 11.25) / 22.5) as usize) % 16]
}

impl State {
    pub fn note(&mut self, t: f64, text: impl Into<String>) {
        if self.log.len() == LOG_LINES {
            self.log.pop_front();
        }
        self.log.push_back((t, text.into()));
    }

    pub fn apply(&mut self, e: &Value) {
        let t = e["t"].as_f64().unwrap_or_default();
        self.log_change(e, t);
        match e["event"].as_str().unwrap_or_default() {
            // carobd says hello too; only carscreen's (or the demo's) speaks for the session.
            "hello" if e["source"] == "carobd" => {}
            "hello" => {
                self.waiting = None;
                self.source = e["source"].as_str().unwrap_or_default().to_owned();
            }
            "obd" => {
                if e["state"] == "connected" {
                    self.obd = Some(e["adapter"].as_str().unwrap_or("adapter").to_owned());
                } else {
                    self.obd = None;
                    self.engine.clear();
                }
            }
            "engine" if e["stale"] == true => self.engine.clear(),
            "engine" => {
                if let Some(fields) = e.as_object() {
                    for (k, v) in fields {
                        if k != "event" && k != "t" {
                            self.engine.insert(k.clone(), v.clone());
                        }
                    }
                }
            }
            "session" => match e["state"].as_str() {
                Some("running") => {
                    let car = &e["car"];
                    let name = [&car["manufacturer"], &car["model"], &car["name"]]
                        .iter()
                        .find_map(|v| v.as_str().filter(|s| !s.is_empty()))
                        .unwrap_or("car")
                        .to_owned();
                    self.car = Some(Car {
                        name,
                        protocol: e["protocol"].as_str().unwrap_or_default().to_owned(),
                        width: e["screen"]["width"].as_u64().unwrap_or_default(),
                        height: e["screen"]["height"].as_u64().unwrap_or_default(),
                    });
                    if self.trip.started.is_none() {
                        self.trip.started = Some(t);
                    }
                }
                Some("stopped") => {
                    self.car = None;
                    self.fps = None;
                    self.mbps = None;
                }
                _ => {}
            },
            "night_mode" => self.night = e["on"].as_bool(),
            "location" => {
                let fix = Fix {
                    fix: e["fix"].as_bool().unwrap_or(false),
                    lat: e["lat"].as_f64(),
                    lon: e["lon"].as_f64(),
                    alt_m: e["alt_m"].as_f64(),
                    speed_kmh: e["speed_kmh"].as_f64(),
                    course_deg: e["course_deg"].as_f64(),
                    sats: e["sats"].as_u64(),
                    hdop: e["hdop"].as_f64(),
                    t,
                };
                self.track(&fix);
                push(&mut self.speeds, fix.speed_kmh.unwrap_or(0.0).round() as u64);
                self.fix = Some(fix);
            }
            "vehicle" => {
                self.vehicle_kmh = e["speed_kmh"].as_f64();
                self.gear = e["gear"].as_str().map(str::to_owned);
            }
            "link" => {
                self.fps = e["fps"].as_f64();
                self.mbps = e["mbps"].as_f64();
                self.rtt_ms = e["rtt_ms"].as_f64();
                push(
                    &mut self.bitrates,
                    (self.mbps.unwrap_or(0.0) * 100.0).round() as u64,
                );
            }
            _ => {}
        }
    }

    /// Logs what changed: session, night mode, gaining or losing the fix, the gear. Not the
    /// once-a-second updates themselves.
    fn log_change(&mut self, e: &Value, t: f64) {
        match e["event"].as_str().unwrap_or_default() {
            "hello" if e["source"] == "carobd" => {}
            "hello" => {
                let source = e["source"].as_str().unwrap_or("?");
                self.note(t, format!("connected to {source}"));
            }
            "obd" => {
                let connected = e["state"] == "connected";
                if connected != self.obd.is_some() {
                    let text = if connected {
                        format!("OBD {}", e["adapter"].as_str().unwrap_or("connected"))
                    } else {
                        "OBD gone".to_owned()
                    };
                    self.note(t, text);
                }
            }
            "session" => {
                let state = e["state"].as_str().unwrap_or("?");
                let car = e["car"]["model"].as_str().unwrap_or_default();
                self.note(t, format!("session {state} {car}").trim_end().to_owned());
            }
            "night_mode" if e["on"].as_bool() != self.night => {
                let on = e["on"].as_bool() == Some(true);
                self.note(t, if on { "night mode on" } else { "night mode off" });
            }
            "location" => {
                let fix = e["fix"].as_bool().unwrap_or(false);
                let had = self.fix.map(|f| f.fix);
                if had != Some(fix) {
                    let sats = e["sats"].as_u64().map_or(String::new(), |s| format!(", {s} sats"));
                    self.note(t, if fix { format!("gps fix{sats}") } else { "gps searching".into() });
                }
            }
            "vehicle" => {
                let gear = e["gear"].as_str().map(str::to_owned);
                if gear.is_some() && gear != self.gear {
                    self.note(t, format!("gear {}", gear.unwrap_or_default()));
                }
            }
            _ => {}
        }
    }

    /// Adds the leg since the last fix to the trip, skipping jumps no car makes.
    fn track(&mut self, fix: &Fix) {
        let (Some(lat), Some(lon), true) = (fix.lat, fix.lon, fix.fix) else {
            return;
        };
        if let Some((plat, plon, pt)) = self.trip.last {
            let metres = haversine(plat, plon, lat, lon);
            let seconds = (fix.t - pt).max(0.001);
            // Under 300 km/h, and not GPS jitter while standing still.
            if metres / seconds < 83.0 && fix.speed_kmh.unwrap_or(0.0) > 1.0 {
                self.trip.metres += metres;
            }
        }
        self.trip.last = Some((lat, lon, fix.t));
        if let Some(kmh) = fix.speed_kmh {
            self.trip.max_kmh = self.trip.max_kmh.max(kmh);
        }
    }

    /// The speed to show big: the car's sensor when it reports one, else GPS.
    pub fn speed(&self) -> Option<f64> {
        self.vehicle_kmh
            .or_else(|| self.fix.and_then(|f| f.speed_kmh))
    }

    pub fn stale(&self, now: f64) -> bool {
        self.fix.is_none_or(|f| now - f.t > STALE_AFTER)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn compass_points() {
        assert_eq!(compass(0.0), "N");
        assert_eq!(compass(338.0), "NNW");
        assert_eq!(compass(84.4), "E");
        assert_eq!(compass(-90.0), "W");
    }

    #[test]
    fn haversine_one_degree_of_latitude() {
        let d = haversine(0.0, 0.0, 1.0, 0.0);
        assert!((d - 111_195.0).abs() < 10.0, "{d}");
    }

    #[test]
    fn trip_counts_moving_legs_only() {
        let mut s = State::default();
        let loc = |t: f64, lat: f64, kmh: f64| {
            json!({"event": "location", "t": t, "fix": true, "lat": lat, "lon": 0.0,
                   "speed_kmh": kmh})
        };
        s.apply(&loc(0.0, 0.0, 0.0));
        s.apply(&loc(1.0, 0.0001, 40.0)); // about 11 m
        s.apply(&loc(2.0, 0.0001, 0.0)); // standing
        s.apply(&loc(3.0, 1.0, 40.0)); // a jump no car makes
        assert!((s.trip.metres - 11.1).abs() < 0.2, "{}", s.trip.metres);
        assert_eq!(s.trip.max_kmh, 40.0);
        assert_eq!(s.speeds.len(), 4);
    }

    #[test]
    fn session_and_vehicle() {
        let mut s = State::default();
        s.apply(&json!({"event": "session", "t": 5.0, "state": "running", "protocol": "carplay",
                        "car": {"name": "CarPlay", "model": "Demo 2020",
                                "manufacturer": null},
                        "screen": {"width": 1060, "height": 480}}));
        let car = s.car.clone().unwrap();
        assert_eq!(car.name, "Demo 2020");
        assert_eq!((car.width, car.height), (1060, 480));
        assert_eq!(s.trip.started, Some(5.0));
        s.apply(&json!({"event": "vehicle", "t": 6.0, "speed_kmh": 47.2, "gear": "D"}));
        assert_eq!(s.speed(), Some(47.2));
        s.apply(&json!({"event": "session", "t": 7.0, "state": "stopped"}));
        assert!(s.car.is_none());
    }
}
