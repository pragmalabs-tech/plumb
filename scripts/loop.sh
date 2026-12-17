#!/usr/bin/env bash
# Remakes the README's clip, docs/screenshots/loop.gif (BRAND-6): an idea, its discussion, the agents
# at work and the feature accepted, in one run of the app on examples/shopfront. The steps are in
# crates/plumb-app/shots/loop.steps, where each frame's name says its moment and how long it shows.
# Needs ImageMagick (`magick`), as scripts/brand.sh does; the clip is committed.
# Usage: scripts/loop.sh [out.gif]
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
out=${1:-"$root/docs/screenshots/loop.gif"}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

mkdir -p "$work/frames" "$work/said" "$(dirname "$out")"
"$root/scripts/shot.sh" loop "$work/frames"

font=/System/Library/Fonts/SFNS.ttf
args=() total=0
for frame in "$work/frames/"[0-9][0-9]-*.png; do
    name=$(basename "$frame" .png)
    IFS=- read -r _ moment long <<<"$name"
    case $moment in
        idea) says="1  You put in an idea" ;;
        discuss) says="2  You discuss it with the Shaper, and agree" ;;
        agents) says="3  Agents build it and check it" ;;
        accept) says="4  You accept it, and it's merged" ;;
        *) echo "loop: $name belongs to no moment"; exit 1 ;;
    esac
    # What the picture is about, under it, in the app's own colours.
    magick "$frame" -resize 1440x -background "#111214" -gravity north -extent 1440x964 \
        -font "$font" -pointsize 30 -fill "#E3E5E8" -gravity south -annotate +0+14 "$says" \
        "$work/said/$name.png"
    args+=(-delay "$long" "$work/said/$name.png")
    total=$((total + long))
done
magick "${args[@]}" -loop 0 +dither -colors 128 -layers optimize "$out"

size=$(wc -c <"$out" | tr -d ' ')
echo "loop: $out, $((total / 100)) s, $((size / 1024)) KB"
# The limits of BRAND-6.
[ "$total" -lt 3000 ] && [ "$size" -lt 5000000 ]
