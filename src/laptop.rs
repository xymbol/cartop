//! The laptop's battery and CPU temperature, from sysfs.

use std::fs;
use std::path::Path;

#[derive(Debug, Default, Clone)]
pub struct Laptop {
    pub battery: Option<u8>,
    pub charging: bool,
    pub cpu_c: Option<f64>,
}

pub fn read() -> Laptop {
    let mut laptop = Laptop::default();
    if let Ok(entries) = fs::read_dir("/sys/class/power_supply") {
        for entry in entries.flatten() {
            let dir = entry.path();
            if text(&dir.join("type")).as_deref() == Some("Battery") {
                laptop.battery = text(&dir.join("capacity")).and_then(|s| s.parse().ok());
                laptop.charging = text(&dir.join("status")).as_deref() == Some("Charging");
                break;
            }
        }
    }
    laptop.cpu_c = cpu_temperature();
    laptop
}

fn text(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_owned())
}

/// The package sensor: k10temp (AMD) or coretemp (Intel), else the first thermal zone.
fn cpu_temperature() -> Option<f64> {
    if let Ok(entries) = fs::read_dir("/sys/class/hwmon") {
        for entry in entries.flatten() {
            let dir = entry.path();
            let name = text(&dir.join("name")).unwrap_or_default();
            if matches!(name.as_str(), "k10temp" | "coretemp" | "zenpower")
                && let Some(milli) = text(&dir.join("temp1_input")).and_then(|s| s.parse::<f64>().ok())
            {
                return Some(milli / 1000.0);
            }
        }
    }
    text(Path::new("/sys/class/thermal/thermal_zone0/temp"))
        .and_then(|s| s.parse::<f64>().ok())
        .map(|m| m / 1000.0)
}
