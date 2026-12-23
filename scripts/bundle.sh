#!/bin/bash
# Build Open Wispr.app into dist/. Needs Rust, cmake and the Xcode command line tools.
set -euo pipefail
cd "$(dirname "$0")/.."
[ -d .tools/venv/bin ] && export PATH="$PWD/.tools/venv/bin:$PATH"
cargo build --release
APP="dist/Open Wispr.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp target/release/open-wispr "$APP/Contents/MacOS/open-wispr"
cp icons/icon.icns "$APP/Contents/Resources/icon.icns"
cp ui/fonts/LICENSE-*.txt THIRD_PARTY.md "$APP/Contents/Resources/"
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
cat > "$APP/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Open Wispr</string>
<key>CFBundleDisplayName</key><string>Open Wispr</string>
<key>CFBundleIdentifier</key><string>app.openwispr.desktop</string>
<key>CFBundleExecutable</key><string>open-wispr</string>
<key>CFBundleIconFile</key><string>icon</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$VERSION</string>
<key>CFBundleVersion</key><string>$VERSION</string>
<key>LSMinimumSystemVersion</key><string>13.0</string>
<key>LSArchitecturePriority</key><array><string>arm64</string></array>
<key>NSHighResolutionCapable</key><true/>
<key>NSMicrophoneUsageDescription</key><string>Open Wispr listens only while you dictate or record a note. Audio stays on this Mac.</string>
<key>NSCalendarsUsageDescription</key><string>Shows your upcoming meetings and names notes after them. Your calendar stays on this Mac.</string>
<key>NSCalendarsFullAccessUsageDescription</key><string>Shows your upcoming meetings and names notes after them. Your calendar stays on this Mac.</string>
</dict></plist>
P
# SIGN_ID can name a Developer ID; the default is a local, ad-hoc signature.
codesign --force --sign "${SIGN_ID:--}" --identifier app.openwispr.desktop "$APP"
codesign --verify --strict "$APP"
echo "Built $APP ($(du -sh "$APP" | cut -f1))"
