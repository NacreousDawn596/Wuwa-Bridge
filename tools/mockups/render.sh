#!/usr/bin/env bash
# Render the static HTML mockups in tools/mockups/ to PNGs used by the site.
# Override the browser with CHROME=/path/to/chrome ./render.sh
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../.." && pwd)"
chrome="${CHROME:-google-chrome}"

shot() {
  local page="$1" out="$2" w="$3" h="$4" budget="${5:-}"
  local args=(
    --headless=new --disable-gpu --hide-scrollbars --no-sandbox
    --disable-dev-shm-usage --force-device-scale-factor=1
    "--window-size=${w},${h}"
  )
  if [ -n "$budget" ]; then args+=("--virtual-time-budget=${budget}"); fi
  "$chrome" "${args[@]}" "--screenshot=${out}" "file://${here}/${page}" >/dev/null 2>&1
  echo "rendered ${out#${root}/} (${w}x${h})"
}

shot dashboard.html "$root/assets/screenshots/dashboard.png" 1600 800
shot controls.html  "$root/assets/screenshots/controls.png"  1440 900
shot mouse.html     "$root/assets/screenshots/mouse.png"     1440 900
shot movement.html  "$root/assets/screenshots/movement.png"  1440 900
shot tester.html    "$root/assets/screenshots/tester.png"    1440 900
shot logs.html      "$root/assets/screenshots/logs.png"      1600 800
shot og.html        "$root/assets/img/og.png"                1200 630 4000
