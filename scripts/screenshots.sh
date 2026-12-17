#!/usr/bin/env bash
# Remakes the screenshots of the running app in docs/screenshots/ (BRAND-3) with
# scripts/shot.sh. No step is by hand, and two runs give the same pixels.
# scripts/loop.sh makes the clip beside them, and scripts/brand.sh the social card from project.png.
# Usage: scripts/screenshots.sh [out dir]
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
out=${1:-"$root/docs/screenshots"}
mkdir -p "$out"
take() { # picture, the steps in crates/plumb-app/shots/ that make it
    rm -f "$out/$1.png"
    "$root/scripts/shot.sh" "$2" "$out/$1.png"
    # shot.sh takes nothing, and says so, when there are no steps of that name.
    [ -f "$out/$1.png" ]
    echo "screenshots: $out/$1.png"
}
take project project
take board board
take page picture-page
take discuss picture-discuss
take agents agents
