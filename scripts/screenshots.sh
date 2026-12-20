#!/usr/bin/env bash
# Remakes the screenshots of the running app in docs/screenshots/ (BRAND-3) with
# scripts/shot.sh. No step is by hand, and two runs give the same pixels.
# scripts/loop.sh makes the clip beside them, and scripts/brand.sh the social card from project.png.
# It fails when a picture isn't at 2x, or when docs/screenshots/ holds one that nothing here makes.
# Usage: scripts/screenshots.sh [out dir]
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
kept="$root/docs/screenshots"
out=${1:-"$kept"}
mkdir -p "$out"
at_2x() { # a picture of the app's window, which opens at 1440x900 points
    local got
    got=$(sips -g pixelWidth -g pixelHeight "$1" 2>/dev/null | awk '/pixel/ { printf "%s ", $2 }')
    [ "$got" = "2880 1800 " ] || { echo "screenshots: $1 isn't 2880x1800 (${got:-missing})"; exit 1; }
}
take() { # picture, the steps in crates/plumb-app/shots/ that make it
    rm -f "$out/$1.png"
    "$root/scripts/shot.sh" "$2" "$out/$1.png"
    # shot.sh takes nothing, and says so, when there are no steps of that name.
    [ -f "$out/$1.png" ]
    at_2x "$out/$1.png"
    echo "screenshots: $out/$1.png, 2880x1800"
}
take project project
take board board
take page picture-page
take discuss picture-discuss
take agents agents

# The README's own folder, also when the pictures went somewhere else: the five, the clip of
# scripts/loop.sh, and no picture of a view that is gone.
for name in project board page discuss agents; do at_2x "$kept/$name.png"; done
for there in "$kept"/*; do
    case $(basename "$there") in
        project.png | board.png | page.png | discuss.png | agents.png | loop.gif) ;;
        *) echo "screenshots: $there is a picture that nothing makes any more"; exit 1 ;;
    esac
done
echo "screenshots: $kept has these five at 2880x1800, the clip, and no other"
