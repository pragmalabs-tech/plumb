#!/usr/bin/env bash
# Builds Plumb.app from a plumb-app binary, then packs it as a zip and a dmg (RELEASE-3).
# Usage: scripts/bundle-macos.sh <version> <plumb-app binary> <out dir>
set -euo pipefail

version=${1:?version, such as 0.2.0}
binary=${2:?path to the plumb-app binary}
out=${3:?output folder}

app="$out/Plumb.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$binary" "$app/Contents/MacOS/plumb-app"
# BRAND-2: the app icon, made from the mark by scripts/brand.sh and committed.
cp "$(dirname "$0")/../design/brand/Plumb.icns" "$app/Contents/Resources/Plumb.icns"

cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Plumb</string>
  <key>CFBundleDisplayName</key><string>Plumb</string>
  <key>CFBundleIdentifier</key><string>tech.pragmalabs.plumb</string>
  <key>CFBundleExecutable</key><string>plumb-app</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleIconFile</key><string>Plumb</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

# BRAND-2: what macOS will look for is in the bundle: Info.plist names an icon that is there, and
# it has every size from 16 to 1024, at 1x and 2x. Each size is unpacked and measured.
icon=$(plutil -extract CFBundleIconFile raw "$app/Contents/Info.plist")
icns="$app/Contents/Resources/${icon%.icns}.icns"
[ -f "$icns" ] || { echo "bundle: Info.plist names the icon $icon, and $icns isn't there"; exit 1; }
sizes=$(mktemp -d)
iconutil -c iconset "$icns" -o "$sizes/icon.iconset"
for s in 16 32 128 256 512; do
    for scale in 1 2; do
        name="icon_${s}x${s}.png" px=$((s * scale))
        if [ $scale = 2 ]; then name="icon_${s}x${s}@2x.png"; fi
        got=$(sips -g pixelWidth -g pixelHeight "$sizes/icon.iconset/$name" 2>/dev/null |
            awk '/pixel/ { printf "%s ", $2 }')
        [ "$got" = "$px $px " ] || { echo "bundle: $icns has no $name of $px px (${got:-missing})"; exit 1; }
        echo "icon: $s pt at ${scale}x is $px px"
    done
done
rm -rf "$sizes"

# Ad-hoc signature: enough to run on Apple silicon. Developer ID signing and
# notarization are a later step (docs/releasing.md).
codesign --force --deep --sign - "$app"

ditto -c -k --keepParent "$app" "$out/Plumb-macos.zip"

stage=$(mktemp -d)
chmod 755 "$stage"
cp -R "$app" "$stage/"
ln -s /Applications "$stage/Applications"
# BRAND-5: Finder opens the dmg as one window with Plumb next to Applications, to drag it in
# (the layout was saved once from Finder into design/brand/dmg/DS_Store), and the volume
# shows Plumb's icon.
brand="$(dirname "$0")/../design/brand"
cp "$brand/dmg/DS_Store" "$stage/.DS_Store"
cp "$brand/Plumb.icns" "$stage/.VolumeIcon.icns"
rw="$out/Plumb-rw.dmg"
hdiutil create -quiet -volname "Plumb $version" -srcfolder "$stage" -ov -format UDRW "$rw"
mnt=$(mktemp -d)
hdiutil attach -quiet -noautoopen -nobrowse -mountpoint "$mnt" "$rw"
SetFile -a C "$mnt"
hdiutil detach -quiet "$mnt"
hdiutil convert -quiet "$rw" -format UDZO -ov -o "$out/Plumb-macos.dmg"
rm -rf "$stage" "$rw" "$mnt"

echo "$out/Plumb-macos.zip"
echo "$out/Plumb-macos.dmg"
echo "icon: Info.plist names $icon, and every size from 16 to 1024 at 1x and 2x is in $icns"
