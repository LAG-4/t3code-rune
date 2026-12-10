#!/bin/sh
# Builds T3 Code Rune for macOS and packages it as a DMG. Run on macOS.
#   apps/desktop/scripts/package-macos.sh [--open]
set -eu

ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
cd "$ROOT"

PROFILE=${PROFILE:-release}
if [ "$PROFILE" = "release" ]; then
    cargo build --release -p t3code-rune
    BIN="$ROOT/target/release/t3code-rune"
else
    cargo build -p t3code-rune
    BIN="$ROOT/target/debug/t3code-rune"
fi

APP="$ROOT/dist/T3 Code Rune.app"
DMG="$ROOT/dist/T3CodeRune.dmg"
rm -rf "$APP" "$DMG"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/t3code-rune"
cp "$ROOT/apps/desktop/packaging/Info.plist" "$APP/Contents/Info.plist"
ICON="$ROOT/apps/desktop/packaging/AppIcon.icns"
if [ ! -f "$ICON" ] && [ -f "$ROOT/apps/desktop/packaging/AppIcon.png" ]; then
    ICONSET=$(mktemp -d)/AppIcon.iconset
    mkdir -p "$ICONSET"
    for size in 16 32 128 256 512; do
        sips -z "$size" "$size" "$ROOT/apps/desktop/packaging/AppIcon.png" --out "$ICONSET/icon_${size}x${size}.png" >/dev/null
        double=$((size * 2))
        sips -z "$double" "$double" "$ROOT/apps/desktop/packaging/AppIcon.png" --out "$ICONSET/icon_${size}x${size}@2x.png" >/dev/null
    done
    iconutil -c icns "$ICONSET" -o "$ICON"
fi
if [ -f "$ICON" ]; then
    cp "$ICON" "$APP/Contents/Resources/AppIcon.icns"
    /usr/libexec/PlistBuddy -c "Add :CFBundleIconFile string AppIcon" "$APP/Contents/Info.plist" 2>/dev/null || true
fi

# Ad-hoc signature: enough for Gatekeeper to accept a locally built, unquarantined app.
codesign --force --deep --sign - "$APP" >/dev/null

hdiutil create -volname "T3 Code Rune" -srcfolder "$APP" -ov -format UDZO "$DMG" >/dev/null
echo "$DMG"
if [ "${1:-}" = "--open" ]; then
    open "$DMG"
fi
