# rerun

A desktop app to manage a Steam game's cloud save files and its achievements and statistics in one place.

> Status: read-only preview. rerun reads your real library, cloud files, achievements and statistics; changes (delete, upload, unlock, edit) are not sent to Steam yet.

## Features

- Library read from the Steam folder: installed games and games with cloud saves or achievements, with search, filters and Open by App ID.
- Exact achievement progress, unlock dates and global rarity, read through the Steam client when a game is selected (can be turned off in Settings).
- Cloud files: table or folder view, regex filter, multi-select, upload, download, backup, delete and forget with confirmation.
- Achievements: filter, sort, search, staged lock and unlock, rarity, unlock dates.
- Statistics: inline editing, increment-only rules, reset.
- Pending changes bar: nothing is written until "Apply changes".
- Steam debug mode: detects the DevTools port, restarts Steam with `-cef-enable-debugging`, or enables it permanently.
- Light and dark themes following the system; English and Brazilian Portuguese.

## Requirements

- Windows 10 or 11 (x64) with the Steam client installed and signed in.
- Keep `rerun.exe`, `rerun-worker.exe` and `steam_api64.dll` in the same folder.
- To build: Rust 1.90 or newer.

## Steam debug mode

Listing cloud files needs Steam's built-in browser DevTools on `127.0.0.1:8080`, which Steam opens only in debug mode. rerun handles it from the "Steam debug mode" menu:

- **Restart Steam in debug mode**: closes Steam and starts it with `-cef-enable-debugging`.
- **Always start Steam in debug mode**: creates `.cef-enable-remote-debugging` in the Steam folder, so the flag is no longer needed.
- **When rerun opens, restart Steam in debug mode if needed**: does it automatically at startup.

Without rerun, run `scripts\steam-debug.bat` (Windows) or `scripts/steam-debug.sh` (Linux). Add `--permanent` to create the marker file.

## How achievements are read

Steam lets a process talk to it as one game at a time, so rerun starts `rerun-worker.exe <app id>` for the selected game. While it reads (a few seconds), Steam shows you as playing that game. When Steam is closed, rerun shows the progress Steam last saved on this computer, which can be incomplete.

## Build and run

```sh
cargo run                    # run (reads the local Steam folder)
cargo test                   # tests
cargo clippy --all-targets -- -D warnings
```

Windows build from Linux or WSL (needs `cargo-xwin`):

```sh
cargo xwin build --release --target x86_64-pc-windows-msvc --workspace
```

Copy `steam_api64.dll` from the `steamworks-sys` build output next to the two executables.

Design screenshots of every main screen: `scripts/design-shots.sh <output-folder>`.

## License

Not decided yet.
