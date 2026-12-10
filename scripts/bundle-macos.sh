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
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

# Ad-hoc signature: enough to run on Apple silicon. Developer ID signing and
# notarization are a later step (docs/releasing.md).
codesign --force --deep --sign - "$app"

ditto -c -k --keepParent "$app" "$out/Plumb-macos.zip"

stage=$(mktemp -d)
cp -R "$app" "$stage/"
ln -s /Applications "$stage/Applications"
hdiutil create -quiet -volname "Plumb $version" -srcfolder "$stage" -ov -format UDZO "$out/Plumb-macos.dmg"
rm -rf "$stage"

echo "$out/Plumb-macos.zip"
echo "$out/Plumb-macos.dmg"
