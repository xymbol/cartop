//! km/h or mph. Neither the cars nor OBD say which the driver uses, so it is a setting (`u`),
//! remembered between runs. Data stays metric; only what is shown converts.

use std::path::PathBuf;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Units {
    #[default]
    Metric,
    Imperial,
}

const KM_PER_MILE: f64 = 1.609_344;
const METRES_PER_FOOT: f64 = 0.3048;

impl Units {
    pub fn toggled(self) -> Self {
        match self {
            Units::Metric => Units::Imperial,
            Units::Imperial => Units::Metric,
        }
    }

    pub fn speed(self, kmh: f64) -> f64 {
        match self {
            Units::Metric => kmh,
            Units::Imperial => kmh / KM_PER_MILE,
        }
    }

    pub fn speed_unit(self) -> &'static str {
        match self {
            Units::Metric => "km/h",
            Units::Imperial => "mph",
        }
    }

    /// A distance in metres, in km or miles.
    pub fn distance(self, metres: f64) -> (f64, &'static str) {
        match self {
            Units::Metric => (metres / 1000.0, "km"),
            Units::Imperial => (metres / 1000.0 / KM_PER_MILE, "mi"),
        }
    }

    /// An altitude in metres, in m or ft.
    pub fn altitude(self, metres: f64) -> (f64, &'static str) {
        match self {
            Units::Metric => (metres, "m"),
            Units::Imperial => (metres / METRES_PER_FOOT, "ft"),
        }
    }

    /// A temperature in °C, in °C or °F.
    pub fn temperature(self, celsius: f64) -> (f64, &'static str) {
        match self {
            Units::Metric => (celsius, "°C"),
            Units::Imperial => (celsius * 9.0 / 5.0 + 32.0, "°F"),
        }
    }

    /// A pressure in kPa, in bar or psi.
    pub fn pressure(self, kpa: f64) -> (f64, &'static str) {
        match self {
            Units::Metric => (kpa / 100.0, "bar"),
            Units::Imperial => (kpa * 0.145_037_7, "psi"),
        }
    }

    fn file() -> PathBuf {
        let state = std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
            .unwrap_or_else(|| PathBuf::from("/tmp"));
        state.join("cartop").join("units")
    }

    pub fn load() -> Self {
        match std::fs::read_to_string(Self::file()).as_deref().map(str::trim) {
            Ok("mph") => Units::Imperial,
            _ => Units::Metric,
        }
    }

    /// Best effort: a read-only state directory only means the choice is not remembered.
    pub fn save(self) {
        let file = Self::file();
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let text = match self {
            Units::Metric => "kmh\n",
            Units::Imperial => "mph\n",
        };
        let tmp = file.with_extension("tmp");
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, &file);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversions() {
        let i = Units::Imperial;
        assert!((i.speed(100.0) - 62.137).abs() < 0.001);
        assert_eq!(i.speed_unit(), "mph");
        let (miles, unit) = i.distance(1609.344);
        assert!((miles - 1.0).abs() < 1e-9);
        assert_eq!(unit, "mi");
        let (feet, unit) = i.altitude(30.48);
        assert!((feet - 100.0).abs() < 1e-9);
        assert_eq!(unit, "ft");
        assert_eq!(Units::Metric.speed(50.0), 50.0);
        assert_eq!(Units::Metric.toggled(), Units::Imperial);
    }
}
