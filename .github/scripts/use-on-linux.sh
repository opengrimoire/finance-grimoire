#!/usr/bin/env bash
# Uses an installed test package on a virtual display, as a new user does.
# Usage: use-on-linux.sh <app> [options of test:app]
set -euo pipefail

app=$1
shift
# A virtual display has no graphics card, and a runner has no desktop services that could answer.
export LIBGL_ALWAYS_SOFTWARE=1
export DBUS_SESSION_BUS_ADDRESS=disabled:
xvfb-run --auto-servernum --server-args="-screen 0 1280x820x24" \
  pnpm run test:app --app "$app" --site test-packages/site --pictures test-packages/pictures "$@"
