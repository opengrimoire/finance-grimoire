#!/usr/bin/env bash
# Opens the real app on a virtual display and saves one screenshot.
# Usage: shot-app.sh [output.png]. FG_SHOT_DELAY sets the seconds before the screenshot.
set -euo pipefail

cd "$(dirname "$0")/.."
output=${1:-$HOME/.cache/finance-grimoire/shots/app.png}
target=${CARGO_TARGET_DIR:-../../target}
size=1280x820
mkdir -p "$(dirname "$output")"

pnpm tauri build --debug --no-bundle

export output size
export app=$target/debug/finance-grimoire
# A software renderer is enough here, and a virtual display has no graphics card.
export LIBGL_ALWAYS_SOFTWARE=1
# Without a desktop session, the app would wait for desktop services that never answer.
export DBUS_SESSION_BUS_ADDRESS=disabled:
xvfb-run --auto-servernum --server-args="-screen 0 ${size}x24" bash -euo pipefail -c '
  "$app" &
  pid=$!
  trap "kill $pid 2>/dev/null || true" EXIT
  sleep "${FG_SHOT_DELAY:-6}"
  kill -0 $pid
  ffmpeg -loglevel error -y -f x11grab -video_size "$size" -i "$DISPLAY" -frames:v 1 "$output"
'
echo "$output"
