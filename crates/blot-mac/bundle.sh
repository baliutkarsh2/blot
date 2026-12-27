#!/bin/bash
# Builds Blot on a Mac. Run it from anywhere inside the project.
#
#   bundle.sh           target/Blot.app for this Mac, to try things out
#   bundle.sh release   the same for both kinds of Mac, packed as out/Blot-Mac.dmg
#   bundle.sh puppet    target/BlotTest.app, which does what a text file says
set -euo pipefail
cd "$(dirname "$0")/../.."
kind=${1:-here}
here=crates/blot-mac

export MACOSX_DEPLOYMENT_TARGET=14.0
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
app=target/Blot.app name=Blot id=dev.ubali.blot extra=()
if [ "$kind" = puppet ]; then
    app=target/BlotTest.app name=BlotTest id=dev.ubali.blot.test extra=(--features puppet)
fi

if [ "$kind" = here ]; then
    targets=("$(rustc -vV | sed -n 's/^host: //p')")
else
    targets=(aarch64-apple-darwin x86_64-apple-darwin)
    rustup target add "${targets[@]}"
fi
built=()
for t in "${targets[@]}"; do
    # Older versions of bash trip over an empty list, hence the odd spelling.
    cargo build --release --locked -p blot-mac --target "$t" ${extra[@]+"${extra[@]}"}
    built+=("target/$t/release/blot-mac")
done

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
lipo -create "${built[@]}" -output "$app/Contents/MacOS/$name"
cp LICENSE THIRD-PARTY.md "$app/Contents/Resources/"

icons=$(mktemp -d)/Blot.iconset
mkdir -p "$icons"
for n in 16 32 128 256; do
    sips -z $n $n crates/blot-mac/pack/icon.png --out "$icons/icon_${n}x${n}.png" >/dev/null
    sips -z $((n * 2)) $((n * 2)) crates/blot-mac/pack/icon.png --out "$icons/icon_${n}x${n}@2x.png" >/dev/null
done
sips -z 512 512 crates/blot-mac/pack/icon.png --out "$icons/icon_512x512.png" >/dev/null
cp crates/blot-mac/pack/icon.png "$icons/icon_512x512@2x.png"
iconutil -c icns "$icons" -o "$app/Contents/Resources/Blot.icns"

why="Blot moves the files you drop on it to the Trash, and back when you ask."
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>$name</string>
    <key>CFBundleIdentifier</key><string>$id</string>
    <key>CFBundleExecutable</key><string>$name</string>
    <key>CFBundleIconFile</key><string>Blot</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$version</string>
    <key>CFBundleVersion</key><string>$version</string>
    <key>LSMinimumSystemVersion</key><string>14.0</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.entertainment</string>
    <key>NSHumanReadableCopyright</key><string>Copyright 2026 Utkarsh Bali. MIT licence.</string>
    <key>LSUIElement</key><true/>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSDesktopFolderUsageDescription</key><string>$why</string>
    <key>NSDocumentsFolderUsageDescription</key><string>$why</string>
    <key>NSDownloadsFolderUsageDescription</key><string>$why</string>
    <key>NSRemovableVolumesUsageDescription</key><string>$why</string>
    <key>NSAppleEventsUsageDescription</key><string>Only Finder can take this file back out of the Trash. Blot asks it when you want a file back.</string>
</dict>
</plist>
PLIST
plutil -lint -s "$app/Contents/Info.plist"

# This signature only says that nothing changed since it was made, and Macs with
# an Apple chip insist on one. It does not say who made it, so macOS warns people.
codesign --force --sign - --identifier "$id" "$app"
codesign --verify --strict "$app"
echo "Built $app for $(lipo -archs "$app/Contents/MacOS/$name")"
[ "$kind" = release ] || exit 0

# The disk image people download.
stage=$(mktemp -d)
ditto "$app" "$stage/Blot.app"
ln -s /Applications "$stage/Applications"
cp "$here/pack/If macOS stops Blot.txt" "$stage/"
mkdir "$stage/.background"
cp "$here/pack/back.png" "$stage/.background/back.png"

mkdir -p out
draft=$(mktemp -d)/draft.dmg
try() { for _ in 1 2 3 4 5; do "$@" && return; sleep 3; done; echo "Gave up on $1 $2"; return 1; }
try hdiutil create -quiet -ov -volname Blot -fs HFS+ -format UDRW -size 24m -srcfolder "$stage" "$draft"
try hdiutil attach -quiet -noautoopen "$draft"
# Finder lays the window out. Without that the image still works and looks plain.
perl -e 'alarm 60; exec @ARGV' osascript "$here/pack/layout.applescript" || echo "The window keeps its plain look"
sync
# Finder or Spotlight can hold on to it for a while. Everything is written by now, so it may be pulled out.
for _ in 1 2 3 4 5 6; do hdiutil detach -quiet /Volumes/Blot && break; sleep 4; done
[ ! -d /Volumes/Blot ] || try hdiutil detach -force -quiet /Volumes/Blot
rm -f out/Blot-Mac.dmg
try hdiutil convert -quiet "$draft" -format UDZO -imagekey zlib-level=9 -o out/Blot-Mac.dmg
try hdiutil verify -quiet out/Blot-Mac.dmg
echo "Built out/Blot-Mac.dmg, $(stat -f %z out/Blot-Mac.dmg) bytes"
