#!/usr/bin/env sh
# Restarts Steam with -cef-enable-debugging (DevTools on 127.0.0.1:8080).
# Pass --permanent to also create the marker file, so Steam always starts in debug mode.
set -eu
TIMEOUT=30
STEAM_DIR=""
for d in "$HOME/.steam/steam" "$HOME/.local/share/Steam" "$HOME/.var/app/com.valvesoftware.Steam/.local/share/Steam"; do
  if [ -d "$d" ]; then STEAM_DIR="$d"; break; fi
done
if ! command -v steam >/dev/null 2>&1; then
  echo "The steam command is not on PATH." >&2
  exit 1
fi
if [ "${1:-}" = "--permanent" ]; then
  if [ -z "$STEAM_DIR" ]; then echo "Steam folder not found." >&2; exit 1; fi
  touch "$STEAM_DIR/.cef-enable-remote-debugging"
  echo "Created $STEAM_DIR/.cef-enable-remote-debugging"
fi
if pgrep -x steam >/dev/null 2>&1; then
  echo "Closing Steam..."
  steam -shutdown >/dev/null 2>&1 || true
  waited=0
  while pgrep -x steam >/dev/null 2>&1; do
    if [ "$waited" -ge "$TIMEOUT" ]; then
      echo "Steam did not close within ${TIMEOUT}s." >&2
      exit 1
    fi
    sleep 1
    waited=$((waited + 1))
  done
  sleep 2
fi
echo "Starting Steam in debug mode..."
nohup steam -cef-enable-debugging >/dev/null 2>&1 &
