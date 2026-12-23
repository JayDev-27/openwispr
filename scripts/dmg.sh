#!/bin/bash
# Packs dist/Open Wispr.app into a disk image with a drag-to-install window.
set -euo pipefail
cd "$(dirname "$0")/.."
APP="dist/Open Wispr.app"; VOL="Open Wispr"
NAME="dist/Open-Wispr-$(/usr/libexec/PlistBuddy -c 'Print CFBundleShortVersionString' "$APP/Contents/Info.plist")-arm64.dmg"
TMP=$(mktemp -d); MNT=""
trap '[ -z "$MNT" ] || hdiutil detach -quiet -force "$MNT" || true; rm -rf "$TMP"' EXIT
[ ! -e "/Volumes/$VOL" ] || { echo "Eject the \"$VOL\" disk first."; exit 1; }
STAGE="$TMP/stage"; mkdir -p "$STAGE/.background"
ditto "$APP" "$STAGE/Open Wispr.app"; ln -s /Applications "$STAGE/Applications"
cp scripts/installer/background.tiff "$STAGE/.background/"; cp icons/icon.icns "$STAGE/.VolumeIcon.icns"
hdiutil create -quiet -volname "$VOL" -srcfolder "$STAGE" -fs HFS+ -format UDRW "$TMP/rw.dmg"
hdiutil attach -quiet -nobrowse -noautoopen "$TMP/rw.dmg"; MNT="/Volumes/$VOL"
python3 scripts/installer/layout.py "$MNT"
xattr -wx com.apple.FinderInfo "0000000000000000040000000000000000000000000000000000000000000000" "$MNT" # custom volume icon
rm -rf "$MNT/.fseventsd" "$MNT/.Trashes"; sync
for i in 1 2 3 4 5; do hdiutil detach -quiet "$MNT" && { MNT=""; break; } || sleep 1; done
[ -z "$MNT" ]
hdiutil convert -quiet -ov "$TMP/rw.dmg" -format UDZO -imagekey zlib-level=9 -o "$NAME"
(cd dist && shasum -a 256 "$(basename "$NAME")" > "$(basename "$NAME").sha256")
du -h "$NAME"
