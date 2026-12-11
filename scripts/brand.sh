#!/usr/bin/env bash
# Makes Plumb's brand pictures from the SVGs in design/brand/ (BRAND-2, BRAND-7):
#   design/brand/Plumb.icns   the app icon, every size from 16 to 1024 at 1x and 2x
#   design/brand/social.png   the 1280x640 social card: the wordmark and docs/screenshots/read.png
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

# The social card, laid out as SVG so the name is in the system font, as in the wordmark.
# Quick Look renders SVG with WebKit but makes square pictures: render 1280 square, keep the
# top half.
magick "$root/docs/screenshots/read.png" -resize 700x "$work/shot.png"
shot64=$(base64 < "$work/shot.png" | tr -d '\n')
shot_h=$(magick identify -format '%h' "$work/shot.png")
cat > "$work/social.svg" <<SVG
<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 1280 1280" width="1280" height="1280">
  <rect width="1280" height="1280" fill="#111214"/>
  <g transform="translate(60 140) scale(2.6)">
    <line x1="32" y1="6" x2="32" y2="27" stroke="#8AB4F8" stroke-width="3.5" stroke-linecap="round"/>
    <path d="M32 24 C41 28 47 37 32 58 C17 37 23 28 32 24 Z" fill="#F2B28A"/>
  </g>
  <g font-family="-apple-system, BlinkMacSystemFont, Helvetica, sans-serif">
    <text x="220" y="262" font-size="84" font-weight="600" letter-spacing="-1" fill="#E3E5E8">Plumb</text>
    <text x="74" y="378" font-size="30" fill="#9DA3AE">Goals, features and specs</text>
    <text x="74" y="420" font-size="30" fill="#9DA3AE">as plain files in your repo.</text>
    <text x="74" y="520" font-size="22" fill="#6B7280">Native for macOS · Claude in the terminal</text>
  </g>
  <rect x="539" y="99" width="702" height="$((shot_h + 2))" fill="#383B43"/>
  <image x="540" y="100" width="700" height="$shot_h" xlink:href="data:image/png;base64,$shot64"/>
</svg>
SVG
qlmanage -t -s 1280 -o "$work" "$work/social.svg" >/dev/null 2>&1
magick "$work/social.svg.png" -crop 1280x640+0+0 +repage "$brand/social.png"
echo "brand: $brand/social.png"
