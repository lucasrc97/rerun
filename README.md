# Hangar

A desktop app to manage a Steam game's cloud save files and its achievements and statistics in one place.

> Status: design preview. The interface runs on sample data; nothing is read from or written to Steam yet, except starting Steam in debug mode.

## Features

- Library sidebar with search, filters and Open by App ID.
- Cloud files: table or folder view, regex filter, multi-select, upload, download, backup, delete and forget with confirmation.
- Achievements: filter, sort, search, staged lock and unlock, rarity, unlock dates.
- Statistics: inline editing, increment-only rules, reset.
- Pending changes bar: nothing is written until "Apply changes".
- Steam debug mode: detects the DevTools port, restarts Steam with `-cef-enable-debugging`, or enables it permanently.
- Light and dark themes following the system; English and Brazilian Portuguese.

## Requirements

- Windows 10 or 11 (x64) with the Steam client installed.
- To build: Rust 1.90 or newer.

## Steam debug mode

Listing cloud files needs Steam's built-in browser DevTools on `127.0.0.1:8080`, which Steam opens only in debug mode. Hangar handles it from the "Steam debug mode" menu:

- **Restart Steam in debug mode**: closes Steam and starts it with `-cef-enable-debugging`.
- **Always start Steam in debug mode**: creates `.cef-enable-remote-debugging` in the Steam folder, so the flag is no longer needed.
- **When Hangar opens, restart Steam in debug mode if needed**: does it automatically at startup.

Without Hangar, run `scripts\steam-debug.bat` (Windows) or `scripts/steam-debug.sh` (Linux). Add `--permanent` to create the marker file.

## Build and run

```sh
cargo run                    # run with sample data
cargo test                   # tests
cargo clippy --all-targets -- -D warnings
```

Windows build from Linux or WSL (needs `cargo-xwin`):

```sh
cargo xwin build --release --target x86_64-pc-windows-msvc
```

Design screenshots of every main screen: `scripts/design-shots.sh <output-folder>`.

## License

Not decided yet.
