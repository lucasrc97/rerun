#!/usr/bin/env sh
# Renders the main screens with mock data to PNG files for design review.
# Usage: scripts/design-shots.sh <output-folder>
set -eu
OUT="${1:?usage: scripts/design-shots.sh <output-folder>}"
mkdir -p "$OUT"
cargo build --features devshot
BIN=./target/debug/rerun
shot() { name=$1; shift; env RERUN_SHOT="$OUT/$name.png" "$@" "$BIN" >/dev/null 2>&1; }
shot files-light
shot files-dark RERUN_THEME=dark RERUN_SELECT=1
shot achievements-light RERUN_TAB=achievements RERUN_SELECT=1
shot achievements-dark-pt RERUN_TAB=achievements RERUN_THEME=dark RERUN_LANG=pt RERUN_SELECT=1
shot stats-light-pt RERUN_TAB=stats RERUN_LANG=pt
shot delete-dialog RERUN_SELECT=1 RERUN_DIALOG=delete
shot delete-dialog-dark-pt RERUN_SELECT=1 RERUN_DIALOG=delete RERUN_LANG=pt RERUN_THEME=dark
shot restart-banner-pt RERUN_RESTART_HINT=1 RERUN_LANG=pt
shot settings-dark-pt RERUN_THEME=dark RERUN_DIALOG=settings RERUN_LANG=pt
shot steam-not-running RERUN_PREVIEW=nosteam
shot empty-game-dark RERUN_PREVIEW=empty RERUN_THEME=dark
shot narrow-files-pt RERUN_SIZE=960x600 RERUN_LANG=pt RERUN_SELECT=1
echo "Saved to $OUT"
