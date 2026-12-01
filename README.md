# Cartop

![cartop in demo mode at the 1060x480 of a car screen](docs/screenshot.png)

A car monitor for the terminal, in the style of btop, made to run on the car's own screen
through [carscreen](https://github.com/xymbol/carscreen). It shows the car's speed, its own GPS, the trip, the
video link to the car and the laptop, and logs what changes.

It reads carscreen's events socket (carscreen `libs/events/SPEC.md`): one JSON object per
line on `$XDG_RUNTIME_DIR/carscreen/events.sock`. It never speaks CarPlay itself.

## Run

```sh
cargo run --release            # the socket; waits for carscreen until a session starts
cargo run --release -- --demo  # a made-up drive, no car needed
cargo run --release -- --replay events.jsonl --speed 4
```

The menu entry is `pkgbuild/cartop.desktop` ("Cartop", in a terminal, as Omarchy opens TUI
apps). For a build that is not on the PATH, copy it to `~/.local/share/applications/` and
point `Exec` at `target/release/cartop`.

In the car, carscreen must be running with its events socket (and the car's GPS) on. Open
cartop in a terminal on the car screen (the CARPLAY-1 workspace).

Record a drive for replays with
`socat -u UNIX-CONNECT:$XDG_RUNTIME_DIR/carscreen/events.sock - > drive.jsonl`.
Recordings hold where the car went: keep them out of git.

Keys: `q` quits, `r` resets the trip, `?` shows the keys (`Esc` closes them, as in gauges and
carview; it never quits), `u` switches between km/h and mph (remembered in
`~/.local/state/cartop/units`; neither the cars nor OBD say which the driver uses).

## Panels

| Panel | From |
| --- | --- |
| speed | the car's speed sensor (`vehicle`), else its GPS |
| car gps | heading, altitude, fix and satellites (`location`) |
| engine | [carobd](https://github.com/xymbol/carobd) over the OBD adapter: rpm, boost, torque, coolant, oil, battery, fuel, load, whatever the car reports, most important first |
| trip | distance, time, average and top speed, speed over the last 5 minutes |
| link | frame rate, bit rate and round trip of the picture (`link`) |
| laptop | battery and CPU temperature, from sysfs |
| log | session, night mode, GPS fix and gear changes |

Colours are the Omarchy theme's roles, the same as gauges and carview (gauges' README,
"Look"): values, labels, borders, accent and the cold, warn and danger colours come from
`~/.local/state/omarchy/current/theme/colors.toml` and change with the theme (or night sync).
Without Omarchy, the terminal's palette.

## Test

`cargo test`. `cargo test render -- --nocapture` prints the screen for a 1060x480 car screen
(132x30 cells).

## License

MIT, see LICENSE.
