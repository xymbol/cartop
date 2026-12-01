//! The Omarchy theme's colour roles, the same ones gauges and carview use (gauges' README,
//! "Look"), read from `~/.local/state/omarchy/current/theme/colors.toml` and again after every
//! theme change. Without Omarchy, the terminal's own palette.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::RwLock;

use ratatui::style::Color;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    /// Values.
    pub text: Color,
    /// Titles and labels: the foreground a third of the way to the background.
    pub label: Color,
    /// Borders and unfilled parts.
    pub track: Color,
    pub accent: Color,
    pub cold: Color,
    pub warn: Color,
    pub danger: Color,
    pub ok: Color,
}

impl Default for Palette {
    /// The terminal's palette, which Omarchy themes anyway.
    fn default() -> Self {
        Self {
            text: Color::Reset,
            label: Color::Gray,
            track: Color::DarkGray,
            accent: Color::Cyan,
            cold: Color::Blue,
            warn: Color::Yellow,
            danger: Color::Red,
            ok: Color::Green,
        }
    }
}

static PALETTE: RwLock<Option<Palette>> = RwLock::new(None);

pub fn colors_file() -> PathBuf {
    std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
        .unwrap_or_default()
        .join("omarchy/current/theme/colors.toml")
}

/// Every `key = "value"` line.
pub fn parse(text: &str) -> HashMap<String, String> {
    text.lines()
        .filter_map(|line| {
            let (key, value) = line.split_once('=')?;
            let value = value.trim().trim_matches(['"', '\'']);
            Some((key.trim().to_owned(), value.to_owned()))
        })
        .collect()
}

fn hex(value: &str) -> Option<(u8, u8, u8)> {
    let v = value.strip_prefix('#')?;
    if v.len() != 6 {
        return None;
    }
    let n = u32::from_str_radix(v, 16).ok()?;
    Some(((n >> 16) as u8, (n >> 8) as u8, n as u8))
}

/// The roles from a colors.toml's values; anything missing keeps the terminal's colour.
pub fn from_colors(colors: &HashMap<String, String>) -> Palette {
    let base = Palette::default();
    let rgb = |key: &str| colors.get(key).and_then(|v| hex(v)).map(|(r, g, b)| Color::Rgb(r, g, b));
    let label = match (colors.get("foreground").and_then(|v| hex(v)), colors.get("lighter_background").and_then(|v| hex(v))) {
        (Some(fg), Some(bg)) => {
            let mix = |a: u8, b: u8| (a as f64 + (b as f64 - a as f64) * 0.35).round() as u8;
            Some(Color::Rgb(mix(fg.0, bg.0), mix(fg.1, bg.1), mix(fg.2, bg.2)))
        }
        _ => None,
    };
    Palette {
        text: rgb("bright_foreground").unwrap_or(base.text),
        label: label.unwrap_or(base.label),
        track: rgb("muted").unwrap_or(base.track),
        accent: rgb("accent").unwrap_or(base.accent),
        cold: rgb("cyan").or(rgb("blue")).unwrap_or(base.cold),
        warn: rgb("yellow").unwrap_or(base.warn),
        danger: rgb("red").unwrap_or(base.danger),
        ok: rgb("green").unwrap_or(base.ok),
    }
}

/// Reads the theme again; call after a theme change.
pub fn reload() {
    let palette = std::fs::read_to_string(colors_file())
        .map(|text| from_colors(&parse(&text)))
        .unwrap_or_default();
    if let Ok(mut p) = PALETTE.write() {
        *p = Some(palette);
    }
}

pub fn get() -> Palette {
    if let Ok(p) = PALETTE.read()
        && let Some(palette) = *p
    {
        return palette;
    }
    reload();
    PALETTE.read().ok().and_then(|p| *p).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Tokyo Night's real values: the same roles as gauges' theme class.
    #[test]
    fn roles_from_a_theme() {
        let colors = parse(
            "mode = \"dark\"\naccent = \"#7aa2f7\"\nmuted = \"#414868\"\nlighter_background = \"#24283b\"\n\
             foreground = \"#a9b1d6\"\nbright_foreground = \"#c0caf5\"\nred = \"#f7768e\"\nyellow = \"#e0af68\"\n\
             green = \"#9ece6a\"\ncyan = \"#449dab\"\nblue = \"#7aa2f7\"\n",
        );
        let p = from_colors(&colors);
        assert_eq!(p.accent, Color::Rgb(0x7a, 0xa2, 0xf7));
        assert_eq!(p.text, Color::Rgb(0xc0, 0xca, 0xf5));
        assert_eq!(p.track, Color::Rgb(0x41, 0x48, 0x68));
        assert_eq!(p.cold, Color::Rgb(0x44, 0x9d, 0xab));
        assert_eq!(p.danger, Color::Rgb(0xf7, 0x76, 0x8e));
        // a9b1d6 a third of the way to 24283b.
        assert_eq!(p.label, Color::Rgb(0x7a, 0x81, 0xa0));
        assert_eq!(from_colors(&HashMap::new()), Palette::default());
    }
}
