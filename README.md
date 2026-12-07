# rerun

A desktop app to manage a Steam game's cloud save files and its achievements and statistics in one place.

> Status: early version (0.1). Changes are written to your real Steam account; files are backed up before they are deleted or replaced.

## Features

- Library read from the Steam folder: installed games and games with cloud saves or achievements, with search, filters and Open by App ID.
- Exact achievement progress, unlock dates and global rarity, read through the Steam client when a game is selected (can be turned off in Settings).
- Cloud files: table or folder view, regex filter, multi-select, upload, download, back up, delete and forget with confirmation. Every cloud file and its download link is listed when Steam runs in debug mode.
- Automatic backups before a delete or an overwrite, in the per-user data folder (`%LOCALAPPDATA%\rerun\backups` on Windows, `~/.local/share/rerun/backups` on Linux).
- Achievements: filter, sort, search, unlock and lock, rarity, unlock dates; protected (server-only) achievements are shown but locked.
- Statistics: inline editing, increment-only and protected rules, reset.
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

## How rerun talks to Steam

- Steam lets a process act as one game at a time, so rerun starts `rerun-worker.exe <app id>` to read or change a game. While it runs (a few seconds), Steam shows you as playing that game.
- When Steam is closed, rerun shows the progress Steam last saved on this computer, which can be incomplete.
- Steam Cloud files (root "Steam Cloud") are changed through the Steam API. Auto-Cloud files (Documents, AppData…) live in normal folders: deleting removes the local file, and Steam updates the cloud the next time the game is played and closed; they cannot be forgotten.
- The full cloud list comes from Steam's cloud web page, read through the debug port. If it asks for a sign-in, use "Open in Steam" once.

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

## Download

Windows builds are on the [Releases](https://github.com/lucasrc97/rerun/releases) page. They are not code-signed: Windows SmartScreen may warn on first run; choose "More info", then "Run anyway".

## License

No license has been chosen yet, so all rights are reserved. The release archive includes the notices of the open-source crates rerun uses.
