//! Drawing. Colours are the Omarchy theme's roles, shared with gauges and carview (src/theme.rs).

use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Paragraph, Sparkline};

use crate::laptop::Laptop;
use crate::theme;
use crate::state::{State, compass};

/// Digits three cells wide and five tall; each cell is drawn two columns wide.
const FONT: [[u8; 5]; 11] = [
    [0b111, 0b101, 0b101, 0b101, 0b111], // 0
    [0b010, 0b110, 0b010, 0b010, 0b111], // 1
    [0b111, 0b001, 0b111, 0b100, 0b111], // 2
    [0b111, 0b001, 0b111, 0b001, 0b111], // 3
    [0b101, 0b101, 0b111, 0b001, 0b001], // 4
    [0b111, 0b100, 0b111, 0b001, 0b111], // 5
    [0b111, 0b100, 0b111, 0b101, 0b111], // 6
    [0b111, 0b001, 0b001, 0b001, 0b001], // 7
    [0b111, 0b101, 0b111, 0b101, 0b111], // 8
    [0b111, 0b101, 0b111, 0b001, 0b111], // 9
    [0b000, 0b000, 0b111, 0b000, 0b000], // -
];

/// `text` (digits and `-`) in the big font, five lines.
pub fn big(text: &str) -> [String; 5] {
    let mut rows: [String; 5] = Default::default();
    for (i, c) in text.chars().enumerate() {
        let glyph = match c {
            '0'..='9' => FONT[c as usize - '0' as usize],
            _ => FONT[10],
        };
        for (row, bits) in rows.iter_mut().zip(glyph) {
            if i > 0 {
                row.push_str("  ");
            }
            for shift in (0..3).rev() {
                row.push_str(if bits >> shift & 1 == 1 { "██" } else { "  " });
            }
        }
    }
    rows
}

fn label(text: &str) -> Span<'static> {
    Span::styled(format!("{text:<9}"), Style::new().fg(theme::get().label))
}

fn value(text: String) -> Span<'static> {
    Span::styled(text, Style::new().fg(theme::get().text).add_modifier(Modifier::BOLD))
}

fn or_dash<T>(v: Option<T>, f: impl Fn(T) -> String) -> String {
    v.map(f).unwrap_or_else(|| "–".into())
}

fn panel(title: &str) -> Block<'static> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(theme::get().track))
        .title(Span::styled(
            format!(" {title} "),
            Style::new().fg(theme::get().accent).add_modifier(Modifier::BOLD),
        ))
}

pub fn draw(frame: &mut Frame, state: &State, laptop: &Laptop, now: f64, clock: &str) {
    let [header, top, bottom, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(9),
        Constraint::Fill(1),
        Constraint::Length(1),
    ])
    .areas(frame.area());

    draw_header(frame, header, state, clock);
    let [speed, position, engine] = Layout::horizontal([
        Constraint::Length(30),
        Constraint::Fill(1),
        Constraint::Fill(1),
    ])
    .areas(top);
    draw_speed(frame, speed, state, now);
    draw_position(frame, position, state, now);
    draw_engine(frame, engine, state);
    // The change log only when there is room for it beside the rest.
    let log_width = if bottom.width >= 110 { 38 } else { 0 };
    let [trip, side, log] = Layout::horizontal([
        Constraint::Fill(3),
        Constraint::Fill(2),
        Constraint::Length(log_width),
    ])
    .areas(bottom);
    draw_trip(frame, trip, state, now);
    if log_width > 0 {
        draw_log(frame, log, state);
    }
    let [link, machine] =
        Layout::vertical([Constraint::Fill(1), Constraint::Length(4)]).areas(side);
    draw_link(frame, link, state);
    draw_laptop(frame, machine, laptop);
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(" q", Style::new().fg(theme::get().accent)),
            Span::styled(" quit ", Style::new().fg(theme::get().label)),
            Span::styled(" r", Style::new().fg(theme::get().accent)),
            Span::styled(" reset trip ", Style::new().fg(theme::get().label)),
            Span::styled(" u", Style::new().fg(theme::get().accent)),
            Span::styled(" km/h or mph ", Style::new().fg(theme::get().label)),
            Span::styled(" ?", Style::new().fg(theme::get().accent)),
            Span::styled(" keys", Style::new().fg(theme::get().label)),
        ])),
        footer,
    );
    if state.help {
        draw_help(frame);
    }
}

/// The keys, over everything, as in gauges and carview: `?` opens it, `?` or Esc closes it.
fn draw_help(frame: &mut Frame) {
    let keys = [
        ("q", "Quit"),
        ("r", "Start the trip over"),
        ("u", "Switch between km/h and mph"),
        ("?, Esc", "Show or hide this help"),
    ];
    let lines: Vec<Line> = keys
        .iter()
        .map(|(key, what)| {
            Line::from(vec![
                Span::styled(format!(" {key:<8}"), Style::new().fg(theme::get().accent).add_modifier(Modifier::BOLD)),
                Span::styled(what.to_string(), Style::new().fg(theme::get().text)),
            ])
        })
        .collect();
    let area = frame.area();
    let width = 44.min(area.width);
    let height = (keys.len() as u16 + 2).min(area.height);
    let popup = Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    };
    frame.render_widget(ratatui::widgets::Clear, popup);
    frame.render_widget(Paragraph::new(lines).block(panel("keys")), popup);
}

fn draw_header(frame: &mut Frame, area: Rect, state: &State, clock: &str) {
    let mut left = vec![Span::styled(
        " cartop ",
        Style::new().fg(theme::get().accent).add_modifier(Modifier::BOLD),
    )];
    match (&state.car, &state.waiting) {
        (Some(car), _) => {
            left.push(Span::raw(format!("· {} ", car.name)));
            left.push(Span::styled(
                format!("· {} {}x{}", car.protocol, car.width, car.height),
                Style::new().fg(theme::get().label),
            ));
            if state.source == "demo" {
                left.push(Span::styled(" · demo", Style::new().fg(theme::get().warn)));
            }
        }
        (None, Some(why)) => left.push(Span::styled(
            format!("· {why}"),
            Style::new().fg(theme::get().label),
        )),
        (None, None) => left.push(Span::styled(
            "· no session",
            Style::new().fg(theme::get().label),
        )),
    }
    let night = match state.night {
        Some(true) => "☾ night",
        Some(false) => "☀ day",
        None => "",
    };
    frame.render_widget(Paragraph::new(Line::from(left)), area);
    frame.render_widget(
        Paragraph::new(format!("{night}  {clock} ")).alignment(Alignment::Right),
        area,
    );
}

fn draw_speed(frame: &mut Frame, area: Rect, state: &State, now: f64) {
    let speed = if state.stale(now) && state.vehicle_kmh.is_none() {
        None
    } else {
        state.speed()
    };
    let units = state.units;
    let text = speed.map_or("--".to_owned(), |s| format!("{:.0}", units.speed(s).max(0.0)));
    let mut lines: Vec<Line> = big(&text)
        .into_iter()
        .map(|r| Line::styled(r, Style::new().add_modifier(Modifier::BOLD)))
        .collect();
    let gps = or_dash(state.fix.and_then(|f| f.speed_kmh), |v| {
        format!("{:.0}", units.speed(v))
    });
    let gear = state.gear.clone().unwrap_or_else(|| "–".into());
    lines.push(Line::from(vec![
        Span::styled(units.speed_unit(), Style::new().fg(theme::get().accent)),
        Span::styled(
            format!("   gps {gps} · gear {gear}"),
            Style::new().fg(theme::get().label),
        ),
    ]));
    frame.render_widget(
        Paragraph::new(lines)
            .alignment(Alignment::Center)
            .block(panel("speed")),
        area,
    );
}

fn draw_position(frame: &mut Frame, area: Rect, state: &State, now: f64) {
    let fix = state.fix;
    let stale = state.stale(now);
    let heading = or_dash(fix.and_then(|f| f.course_deg), |d| {
        format!("{} {:.0}°", compass(d), d)
    });
    let quality = match fix {
        None => "no data".to_owned(),
        Some(_) if stale => "stale".to_owned(),
        Some(f) if !f.fix => "searching".to_owned(),
        Some(f) => format!("fix · {} sats", or_dash(f.sats, |s| s.to_string())),
    };
    let lines = vec![
        Line::from(vec![label("heading"), value(heading)]),
        Line::from(vec![
            label("altitude"),
            value(or_dash(fix.and_then(|f| f.alt_m), |a| {
                let (v, unit) = state.units.altitude(a);
                format!("{v:.0} {unit}")
            })),
        ]),
        Line::from(vec![label("gps"), value(quality)]),
        Line::from(vec![
            label("hdop"),
            value(or_dash(fix.and_then(|f| f.hdop), |h| format!("{h:.1}"))),
        ]),
        Line::from(vec![
            label("position"),
            value(or_dash(
                fix.and_then(|f| Some((f.lat?, f.lon?))),
                |(la, lo)| format!("{la:.4}, {lo:.4}"),
            )),
        ]),
    ];
    frame.render_widget(Paragraph::new(lines).block(panel("car gps")), area);
}

fn draw_engine(frame: &mut Frame, area: Rect, state: &State) {
    let units = state.units;
    let get = |key: &str| state.engine.get(key).and_then(serde_json::Value::as_f64);
    let temp = |key: &str| {
        or_dash(get(key), |c| {
            let (v, unit) = units.temperature(c);
            format!("{v:.0}{unit}")
        })
    };
    // Only what the car reports (a car without a turbo shows no boost row), most important
    // first; rows that do not fit the panel drop off the end.
    let mut lines = Vec::new();
    let mut row = |name: &str, key: &str, text: String| {
        if state.obd.is_none() || state.engine.contains_key(key) {
            lines.push(Line::from(vec![label(name), value(text)]));
        }
    };
    row("rpm", "rpm", or_dash(get("rpm"), |v| format!("{v:.0}")));
    row("boost", "boost_kpa", or_dash(get("boost_kpa"), |v| {
        let (p, unit) = units.pressure(v);
        format!("{p:+.2} {unit}")
    }));
    row("torque", "torque_nm", or_dash(get("torque_nm"), |v| format!("{v:.0} Nm")));
    row("coolant", "coolant_c", temp("coolant_c"));
    row("oil", "oil_c", temp("oil_c"));
    row("battery", "battery_v", or_dash(get("battery_v"), |v| format!("{v:.1} V")));
    row("fuel", "fuel_pct", or_dash(get("fuel_pct"), |v| format!("{v:.0}%")));
    row("load", "load_pct", or_dash(get("load_pct"), |v| format!("{v:.0}%")));
    lines.truncate((area.height as usize).saturating_sub(3));
    let status = state.obd.clone().unwrap_or_else(|| "OBD not connected".to_owned());
    lines.push(Line::styled(status, Style::new().fg(theme::get().label)));
    frame.render_widget(Paragraph::new(lines).block(panel("engine")), area);
}

fn draw_trip(frame: &mut Frame, area: Rect, state: &State, now: f64) {
    let block = panel("trip");
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let [summary, chart] =
        Layout::vertical([Constraint::Length(2), Constraint::Fill(1)]).areas(inner);
    let trip = &state.trip;
    let seconds = trip.started.map_or(0.0, |s| (now - s).max(0.0));
    let units = state.units;
    let (distance, distance_unit) = units.distance(trip.metres);
    let average = if seconds > 0.0 {
        distance / (seconds / 3600.0)
    } else {
        0.0
    };
    let duration = format!(
        "{}:{:02}",
        (seconds / 3600.0) as u64,
        (seconds / 60.0) as u64 % 60
    );
    frame.render_widget(
        Paragraph::new(vec![
            Line::from(vec![
                value(format!("{distance:.1} {distance_unit}")),
                Span::raw("  ·  "),
                value(duration),
                Span::raw("  ·  avg "),
                value(format!("{average:.0}")),
                Span::raw("  ·  max "),
                value(format!(
                    "{:.0} {}",
                    units.speed(trip.max_kmh),
                    units.speed_unit()
                )),
            ]),
            Line::styled(
                "speed, last 5 minutes",
                Style::new().fg(theme::get().label),
            ),
        ]),
        summary,
    );
    let width = chart.width as usize;
    let data: Vec<u64> = state
        .speeds
        .iter()
        .skip(state.speeds.len().saturating_sub(width))
        .copied()
        .collect();
    frame.render_widget(
        Sparkline::default()
            .data(&data)
            .max(140)
            .style(Style::new().fg(theme::get().accent)),
        chart,
    );
}

fn draw_link(frame: &mut Frame, area: Rect, state: &State) {
    let block = panel("link");
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let [text, chart] =
        Layout::vertical([Constraint::Length(2), Constraint::Fill(1)]).areas(inner);
    frame.render_widget(
        Paragraph::new(vec![
            Line::from(vec![
                value(or_dash(state.fps, |f| format!("{f:.0} fps"))),
                Span::raw(" · "),
                value(or_dash(state.mbps, |m| format!("{m:.1} Mb/s"))),
            ]),
            Line::from(vec![
                label("rtt"),
                value(or_dash(state.rtt_ms, |r| format!("{r:.0} ms"))),
            ]),
        ]),
        text,
    );
    let width = chart.width as usize;
    let data: Vec<u64> = state
        .bitrates
        .iter()
        .skip(state.bitrates.len().saturating_sub(width))
        .copied()
        .collect();
    frame.render_widget(
        Sparkline::default()
            .data(&data)
            .style(Style::new().fg(theme::get().cold)),
        chart,
    );
}

fn draw_log(frame: &mut Frame, area: Rect, state: &State) {
    let rows = area.height.saturating_sub(2) as usize;
    let lines: Vec<Line> = state
        .log
        .iter()
        .skip(state.log.len().saturating_sub(rows))
        .map(|(t, text)| {
            let secs = *t as i64;
            // Local time from the offset `date` gives, to keep the dependencies small.
            let local = (secs + crate::utc_offset()).rem_euclid(86_400);
            Line::from(vec![
                Span::styled(
                    format!(
                        "{:02}:{:02}:{:02} ",
                        local / 3600 % 24,
                        local / 60 % 60,
                        local % 60
                    ),
                    Style::new().fg(theme::get().label),
                ),
                Span::raw(text.clone()),
            ])
        })
        .collect();
    frame.render_widget(Paragraph::new(lines).block(panel("log")), area);
}

fn draw_laptop(frame: &mut Frame, area: Rect, laptop: &Laptop) {
    let battery = or_dash(laptop.battery, |b| {
        format!("{b}%{}", if laptop.charging { " ⚡" } else { "" })
    });
    let lines = vec![
        Line::from(vec![label("battery"), value(battery)]),
        Line::from(vec![
            label("cpu"),
            value(or_dash(laptop.cpu_c, |c| format!("{c:.0}°C"))),
        ]),
    ];
    frame.render_widget(Paragraph::new(lines).block(panel("laptop")), area);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn big_digits() {
        let rows = big("47");
        assert_eq!(rows[0], "██  ██  ██████");
        assert_eq!(rows[2], "██████      ██");
        assert!(rows.iter().all(|r| r.chars().count() == 14));
    }
}

#[cfg(test)]
mod render {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use serde_json::json;

    use super::*;

    /// Draws a running session on a 1060x480 car screen in cells (about 8x16 per
    /// cell) and prints it: `cargo test render -- --nocapture`.
    #[test]
    fn draws_a_session() {
        let mut state = State::default();
        let t = 1_000.0;
        for e in [
            json!({"event": "hello", "t": t, "source": "carscreen"}),
            json!({"event": "session", "t": t, "state": "running", "protocol": "carplay",
                   "car": {"name": "CarPlay", "model": "Demo 2020"},
                   "screen": {"width": 1060, "height": 480}}),
            json!({"event": "night_mode", "t": t, "on": true}),
            json!({"event": "location", "t": t + 1.0, "fix": true, "lat": -34.6037,
                   "lon": -58.3816, "alt_m": 25.0, "speed_kmh": 47.0, "course_deg": 338.0,
                   "sats": 9, "hdop": 0.9}),
            json!({"event": "vehicle", "t": t + 1.0, "speed_kmh": 47.2, "gear": "D"}),
            json!({"event": "link", "t": t + 1.0, "fps": 30.0, "mbps": 6.1, "rtt_ms": 4.0}),
            json!({"event": "hello", "t": t, "source": "carobd"}),
            json!({"event": "obd", "t": t, "state": "connected", "adapter": "STN2255 v5.13.1"}),
            json!({"event": "engine", "t": t + 1.0, "rpm": 873.0, "coolant_c": 100.0,
                   "oil_c": 105.0, "load_pct": 25.0, "battery_v": 14.5, "fuel_pct": 60.0,
                   "boost_kpa": 110.0, "torque_nm": 205.0}),
        ] {
            state.apply(&e);
        }
        let laptop = Laptop { battery: Some(81), charging: false, cpu_c: Some(52.0) };
        let mut terminal = Terminal::new(TestBackend::new(132, 30)).unwrap();
        terminal
            .draw(|f| draw(f, &state, &laptop, t + 2.0, "21:47"))
            .unwrap();
        let buffer = terminal.backend().buffer();
        let text: String = (0..buffer.area.height)
            .map(|y| {
                (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
                    + "\n"
            })
            .collect();
        println!("{text}");
        for needle in ["Demo 2020", "☾ night", "NNW 338°", "gear D", "30 fps", "81%",
                       "session running", "gps fix, 9 sats", "873", "100°C", "105°C", "14.5 V",
                       "+1.10 bar", "205 Nm", "STN2255", "OBD STN2255"] {
            assert!(text.contains(needle), "{needle} missing");
        }

        state.units = crate::units::Units::Imperial;
        terminal
            .draw(|f| draw(f, &state, &laptop, t + 2.0, "21:47"))
            .unwrap();
        let buffer = terminal.backend().buffer();
        let text: String = buffer.content().iter().map(|c| c.symbol()).collect();
        for needle in ["mph", "0.0 mi", "82 ft", "212°F", "+15.95 psi"] {
            assert!(text.contains(needle), "{needle} missing in mph");
        }

        // The keys overlay draws over the panels.
        state.help = true;
        terminal
            .draw(|f| draw(f, &state, &laptop, t + 2.0, "21:47"))
            .unwrap();
        let text: String = terminal.backend().buffer().content().iter().map(|c| c.symbol()).collect();
        assert!(text.contains("Show or hide this help"));
        assert!(text.contains("Start the trip over"));
    }
}
