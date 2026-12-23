#!/bin/bash
# Pack dist/Open Wispr.app into a disk image. Run scripts/bundle.sh first.
set -euo pipefail
cd "$(dirname "$0")/../dist"
NAME="Open-Wispr-$(/usr/libexec/PlistBuddy -c 'Print CFBundleShortVersionString' "Open Wispr.app/Contents/Info.plist")-arm64.dmg"
STAGE=$(mktemp -d)
trap 'rm -rf "$STAGE"' EXIT
ditto "Open Wispr.app" "$STAGE/Open Wispr.app"
ln -s /Applications "$STAGE/Applications"
hdiutil create -quiet -ov -volname "Open Wispr" -srcfolder "$STAGE" -format UDZO "$NAME"
shasum -a 256 "$NAME" > "$NAME.sha256"
echo "Built dist/$NAME"
