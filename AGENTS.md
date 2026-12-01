# AGENTS.md

cartop: a btop-style car monitor (Rust, ratatui) that reads carscreen's events socket
(https://github.com/xymbol/carscreen, `libs/events/SPEC.md` is the contract). Keep it protocol neutral: nothing
here knows about CarPlay. Read README.md first.

- `src/source.rs`: the socket (reconnects), `--replay`, `--demo`.
- `src/state.rs`: state from events, the trip, the change log.
- `src/ui.rs`: drawing; terminal palette colours only, so the Omarchy theme applies.
- `src/laptop.rs`: battery and CPU temperature from sysfs.

Check layout changes with `cargo test render -- --nocapture` (132x30, a 1060x480 car
screen). Never commit recorded drives or real coordinates. Commit titles 50 characters at
most, no em or en dashes; trailers read `Co-authored-by:`.

Sibling app: gauges (https://github.com/xymbol/gauges, graphical instruments, same socket).
Engine data comes from carobd (https://github.com/xymbol/carobd) on
`$XDG_RUNTIME_DIR/carscreen/obd.sock`; cartop works without it. Night-mode theme sync lives
in carscreen's bar plugin.

App names are one lowercase word (`carscreen`, `cartop`, `gauges`, `carview`, `carobd`). They
take a capital only where the position needs one: `#` headings, app launchers and window
titles, and the start of a sentence. The capital is title case, first letter only:
`Cartop`.
