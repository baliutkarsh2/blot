#!/bin/bash
# Builds Blot.app. Run it on a Mac from anywhere inside the project.
set -euo pipefail
cd "$(dirname "$0")/../.."

export MACOSX_DEPLOYMENT_TARGET=14.0
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
cargo build --release -p blot-mac

app=target/Blot.app
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp target/release/blot-mac "$app/Contents/MacOS/Blot"

icons=$(mktemp -d)/Blot.iconset
mkdir -p "$icons"
for n in 16 32 128 256; do
    sips -z $n $n assets/blot.png --out "$icons/icon_${n}x${n}.png" >/dev/null
    sips -z $((n * 2)) $((n * 2)) assets/blot.png --out "$icons/icon_${n}x${n}@2x.png" >/dev/null
done
sips -z 512 512 assets/blot.png --out "$icons/icon_512x512.png" >/dev/null
iconutil -c icns "$icons" -o "$app/Contents/Resources/Blot.icns"

cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>Blot</string>
    <key>CFBundleIdentifier</key><string>dev.ubali.blot</string>
    <key>CFBundleExecutable</key><string>Blot</string>
    <key>CFBundleIconFile</key><string>Blot</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$version</string>
    <key>CFBundleVersion</key><string>$version</string>
    <key>LSMinimumSystemVersion</key><string>14.0</string>
    <key>LSUIElement</key><true/>
    <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

# A signature made on this Mac is enough to run it here. Giving it to other
# people needs a paid developer certificate and a check by Apple.
codesign --force --sign - "$app"
echo "Built $app"
