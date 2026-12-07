#!/usr/bin/env sh
# Renders the main screens with mock data to PNG files for design review.
# Usage: scripts/design-shots.sh <output-folder>
set -eu
OUT="${1:?usage: scripts/design-shots.sh <output-folder>}"
mkdir -p "$OUT"
cargo build --features devshot
BIN=./target/debug/hangar
shot() { name=$1; shift; env HANGAR_SHOT="$OUT/$name.png" "$@" "$BIN" >/dev/null 2>&1; }
shot files-light
shot files-dark HANGAR_THEME=dark HANGAR_SELECT=1
shot achievements-light HANGAR_TAB=achievements HANGAR_SELECT=1
shot achievements-dark-pt HANGAR_TAB=achievements HANGAR_THEME=dark HANGAR_LANG=pt HANGAR_SELECT=1
shot stats-light-pt HANGAR_TAB=stats HANGAR_LANG=pt
shot delete-dialog HANGAR_SELECT=1 HANGAR_DIALOG=delete
shot delete-dialog-dark-pt HANGAR_SELECT=1 HANGAR_DIALOG=delete HANGAR_LANG=pt HANGAR_THEME=dark
shot restart-banner-pt HANGAR_RESTART_HINT=1 HANGAR_LANG=pt
shot settings-dark-pt HANGAR_THEME=dark HANGAR_DIALOG=settings HANGAR_LANG=pt
shot steam-not-running HANGAR_PREVIEW=nosteam
shot empty-game-dark HANGAR_PREVIEW=empty HANGAR_THEME=dark
shot narrow-files-pt HANGAR_SIZE=960x600 HANGAR_LANG=pt HANGAR_SELECT=1
echo "Saved to $OUT"
