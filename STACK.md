# STACK.md

## Project

`rerun`: a Windows desktop app to manage a Steam game's cloud save files and its achievements/statistics from one place.

## Kickoff Decisions

- Preset: desktop app. Phase 1 (UI on mock data) is done. The user rejected mock data in the app: it must show the real library. Phase 2 read real data. Phase 3 (current, asked for on 2026-12-07) writes: achievements, stats and cloud files, with automatic backups.
- UI: light and dark following the system, manual toggle; WCAG 2.2 AA; languages pt-BR and en (switchable at runtime).
- Steam debug mode: the app automates `-cef-enable-debugging` (permanent marker file in the Steam folder, or restart Steam with the flag), plus a launcher script.
- Tests: critical parts. Lint and format: `cargo fmt` + `cargo clippy -D warnings`. CI: not yet (no remote).
- Build: Windows x64 `.exe`, cross-compiled from WSL2 with `cargo-xwin`, output to a temporary folder outside the project.
- README: English, short, essentials, no credits or links to other repositories.
- Commits: allowed, local only, on `feat/*` branches, Conventional Commits in English, real dates. Push, tags and releases: ask.
- App name: `rerun`, always lowercase (chosen by the user).

## Stack

- Rust (edition 2024), eframe/egui 0.38, egui_extras (tables), egui-phosphor (icons).
- Real data: `src/library.rs` + `src/vdf.rs` read the Steam folder (text and binary VDF, appinfo.vdf). `worker/` (`rerun-worker`, steamworks-rs 0.13) reads one game's achievements and stats through the Steam client; `src/live.rs` runs it and merges the result.
- Writes: `src/ops.rs` (apply, upload, download, backup, delete, forget) runs worker commands (`read`, `apply`, `cloud_read`, `cloud_write`, `cloud_delete`, `cloud_forget`; JSON on stdin) on a background job.
- `src/cdp.rs`: Steam CEF DevTools on 127.0.0.1:8080 (tungstenite, plain HTTP) runs a `fetch` of `store.steampowered.com/account/remotestorageapp` in a store page for the full cloud list and download links (ureq). File dialogs: rfd.

## Commands

- Run (Linux/WSLg; under WSL it reads the Windows Steam folder): `cargo run`
- Real-data screenshot: `RERUN_SHOT=out.png RERUN_REAL=<app id> cargo run --features devshot`
- Lint: `cargo fmt --check && cargo clippy --all-targets -- -D warnings` (also with `--features devshot`)
- Design screenshots: `scripts/design-shots.sh <folder>` (dev-only `devshot` feature)
- Test: `cargo test`
- Windows build: `cargo xwin build --release --target x86_64-pc-windows-msvc --workspace --target-dir <temporary folder outside the project>`; ship `steam_api64.dll` next to both executables.

## Conventions

- `src/ui/` holds views only; `src/theme.rs` is the single source of design tokens (mirrors DESIGN.md); `src/i18n.rs` holds every user-facing string.
- `src/mock.rs` provides fictional data for design screenshots only (`devshot`); the app itself never shows it. Views read only from `src/model.rs` types.
- `src/steam.rs` holds OS integration (Steam path, debug port probe, restart with the flag).

## References

- Design system: DESIGN.md.
