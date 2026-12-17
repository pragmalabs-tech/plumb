#!/usr/bin/env bash
# Makes Plumb's brand pictures from the SVGs in design/brand/ (BRAND-2, BRAND-7):
#   design/brand/Plumb.icns   the app icon, every size from 16 to 1024 at 1x and 2x
#   design/brand/social.png   the 1280x640 social card: the wordmark and docs/screenshots/project.png
# Needs ImageMagick (`magick`) and macOS's `iconutil`; the outputs are committed, so CI and
# the release need neither. Run it again after changing the mark or the screenshots.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
brand="$root/design/brand"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# The icon: render once at 1024, then every size macOS asks for.
magick -background none -density 192 "$brand/icon.svg" -resize 1024x1024 "$work/icon-1024.png"
set_dir="$work/Plumb.iconset"
mkdir -p "$set_dir"
for s in 16 32 128 256 512; do
    magick "$work/icon-1024.png" -resize "${s}x${s}" "$set_dir/icon_${s}x${s}.png"
    magick "$work/icon-1024.png" -resize "$((s * 2))x$((s * 2))" "$set_dir/icon_${s}x${s}@2x.png"
done
iconutil -c icns "$set_dir" -o "$brand/Plumb.icns"
echo "brand: $brand/Plumb.icns"

# The social card: the wordmark (the mark and the name in the system font), what Plumb is, and
# project.png. The stroke gives the name the wordmark's weight, because ImageMagick takes only a
# variable font's regular one.
font=/System/Library/Fonts/SFNS.ttf
magick "$root/docs/screenshots/project.png" -resize 700x -bordercolor "#383B43" -border 1 "$work/shot.png"
magick -background none -density 288 "$brand/mark.svg" -resize x166 "$work/mark.png"
magick -size 1280x640 "xc:#111214" \
    "$work/mark.png" -geometry +60+140 -composite \
    "$work/shot.png" -geometry +539+99 -composite \
    -font "$font" \
    -pointsize 84 -fill "#E3E5E8" -stroke "#E3E5E8" -strokewidth 2.5 -annotate +220+262 "Plumb" \
    -stroke none \
    -pointsize 30 -fill "#9DA3AE" -annotate +74+378 "You decide what and why." \
    -annotate +74+420 "Agents build it and check it." \
    -pointsize 22 -fill "#6B7280" -annotate +74+520 "Native for macOS · Plain files in your repo" \
    -strip -depth 8 "$brand/social.png"
echo "brand: $brand/social.png"
