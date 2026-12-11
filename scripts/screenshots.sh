#!/usr/bin/env bash
# Remakes the screenshots of the running app in docs/screenshots/ (BRAND-3), from a copy of
# examples/shopfront, with the screenshot harness (feature `shot`, see crates/plumb-app/src/shot.rs).
# No step is by hand, and two runs give the same pixels.
# Usage: scripts/screenshots.sh [out dir]
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
out=${1:-"$root/docs/screenshots"}
mkdir -p "$out"

# A copy outside any git repo: no branch in the title bar, nothing written to the fixture.
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp -R "$root/examples/shopfront" "$work/shopfront"

cargo build -q -p plumb-app --features shot --manifest-path "$root/Cargo.toml"
app="$root/target/debug/plumb-app"

shot() {
    local name=$1 steps=$2
    local dir="$work/run-$name"
    mkdir -p "$dir"
    PLUMB_STILL=1 PLUMB_SHOT="$dir" PLUMB_STEPS="ready | $steps | move 1100 12 | wait 500 | shot $name | quit" \
        "$app" "$work/shopfront" >/dev/null 2>&1
    cp "$dir/$name.png" "$out/$name.png"
    echo "screenshots: $out/$name.png"
}

shot read "open intent/features/checkout.md | wait 800"
shot tree "open intent/features/checkout.md | view tree | select CHECKOUT-5 | wait 800"
shot issues "view issues | wait 800"
shot designs "view designs | dselect coupon-field | wait 3000"
shot fix "view issues | issue 0 | wait 800"
