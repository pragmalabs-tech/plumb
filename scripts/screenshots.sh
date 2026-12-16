#!/usr/bin/env bash
# Remakes the screenshots of the running app in docs/screenshots/ (BRAND-3) with
# scripts/shot.sh. No step is by hand, and two runs give the same pixels.
# Usage: scripts/screenshots.sh [out dir]
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
out=${1:-"$root/docs/screenshots"}
mkdir -p "$out"
for name in read tree issues designs fix; do
    "$root/scripts/shot.sh" "$name" "$out/$name.png"
    echo "screenshots: $out/$name.png"
done
