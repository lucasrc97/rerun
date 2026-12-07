# STACK.md

## Project

Hangar: a Windows desktop app to manage a Steam game's cloud save files and its achievements/statistics from one place.

## Kickoff Decisions

- Preset: desktop app. Phase 1 is the UI only, with mock data, until the user approves it; the Steam backend comes after.
- UI: light and dark following the system, manual toggle; WCAG 2.2 AA; languages pt-BR and en (switchable at runtime).
- Steam debug mode: the app automates `-cef-enable-debugging` (permanent marker file in the Steam folder, or restart Steam with the flag), plus a launcher script.
- Tests: critical parts. Lint and format: `cargo fmt` + `cargo clippy -D warnings`. CI: not yet (no remote).
- Build: Windows x64 `.exe`, cross-compiled from WSL2 with `cargo-xwin`, output to a temporary folder outside the project.
- README: English, short, essentials, no credits or links to other repositories.
- Commits: allowed, local only, on `feat/*` branches, Conventional Commits in English, real dates. Push, tags and releases: ask.
- App name "Hangar" is a working name (default taken, easy to rename).

## Stack

- Rust (edition 2024), eframe/egui 0.38, egui_extras (tables), egui-phosphor (icons).
- Later phases: steamworks-rs (achievements/stats, cloud), tungstenite (Steam CEF DevTools on 127.0.0.1:8080), VDF parsing.

## Commands

- Run (Linux/WSLg, mock UI): `cargo run`
- Lint: `cargo fmt --check && cargo clippy --all-targets -- -D warnings` (also with `--features devshot`)
- Design screenshots: `scripts/design-shots.sh <folder>` (dev-only `devshot` feature)
- Test: `cargo test`
- Windows build: `cargo xwin build --release --target x86_64-pc-windows-msvc --target-dir <temporary folder outside the project>`

## Conventions

- `src/ui/` holds views only; `src/theme.rs` is the single source of design tokens (mirrors DESIGN.md); `src/i18n.rs` holds every user-facing string.
- `src/mock.rs` provides fake data until the backend exists; views read only from `src/model.rs` types.
- `src/steam.rs` holds OS integration (Steam path, debug port probe, restart with the flag).

## References

- Design system: DESIGN.md.
