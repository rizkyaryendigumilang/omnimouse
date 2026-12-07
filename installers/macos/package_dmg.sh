#!/usr/bin/env bash
# OmniMouse Studio - macOS Universal .app & .dmg Installer Packager
# Usage: ./installers/macos/package_dmg.sh <VERSION_TAG> <ARM64_BIN> [X64_BIN]

set -euo pipefail

VERSION_TAG="${1:-v2.0.0}"
VERSION_NUM="${VERSION_TAG#v}"
ARM64_BIN="${2:?Missing ARM64 binary path}"
X64_BIN="${3:-}"

OUT_DIR="dist-release"
STAGE_DIR="build-macos-stage"
APP_NAME="OmniMouse Studio.app"
if [[ -n "$X64_BIN" && -f "$X64_BIN" ]]; then
  DMG_NAME="omnimouse-${VERSION_TAG}-macos-universal.dmg"
else
  DMG_NAME="omnimouse-${VERSION_TAG}-macos-arm64.dmg"
fi

rm -rf "$STAGE_DIR"
mkdir -p "$OUT_DIR" "$STAGE_DIR/$APP_NAME/Contents/MacOS" "$STAGE_DIR/$APP_NAME/Contents/Resources"

# Combine Apple Silicon + Intel into Universal Binary if both provided
if [[ -n "$X64_BIN" && -f "$X64_BIN" ]]; then
  echo "Creating macOS Universal Binary (arm64 + x86_64)..."
  lipo -create -output "$STAGE_DIR/$APP_NAME/Contents/MacOS/OmniMouse" "$ARM64_BIN" "$X64_BIN"
else
  echo "Packaging single-arch macOS binary..."
  cp "$ARM64_BIN" "$STAGE_DIR/$APP_NAME/Contents/MacOS/OmniMouse"
fi
chmod +x "$STAGE_DIR/$APP_NAME/Contents/MacOS/OmniMouse"

# Generate Apple .icns bundle icon from assets/omnimouse.png when available
ICON_KEY=""
if [[ -f "assets/omnimouse.png" ]] && command -v sips >/dev/null && command -v iconutil >/dev/null; then
  ICONSET_DIR="$STAGE_DIR/OmniMouse.iconset"
  mkdir -p "$ICONSET_DIR"
  for sz in 16 32 128 256 512; do
    sips -z "$sz" "$sz" "assets/omnimouse.png" --out "$ICONSET_DIR/icon_${sz}x${sz}.png" >/dev/null
    dbl=$((sz * 2))
    if [[ $dbl -le 512 ]]; then
      sips -z "$dbl" "$dbl" "assets/omnimouse.png" --out "$ICONSET_DIR/icon_${sz}x${sz}@2x.png" >/dev/null
    fi
  done
  iconutil -c icns "$ICONSET_DIR" -o "$STAGE_DIR/$APP_NAME/Contents/Resources/OmniMouse.icns"
  rm -rf "$ICONSET_DIR"
  ICON_KEY="<key>CFBundleIconFile</key><string>OmniMouse</string>"
fi

# Copy reference docs into bundle Resources
cp README.md "$STAGE_DIR/$APP_NAME/Contents/Resources/" || true
cp OmniMouse_Master_Cheatsheet_Complete.md "$STAGE_DIR/$APP_NAME/Contents/Resources/" || true

# Write Info.plist
cat > "$STAGE_DIR/$APP_NAME/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleDisplayName</key>
    <string>OmniMouse Studio</string>
    <key>CFBundleExecutable</key>
    <string>OmniMouse</string>
    ${ICON_KEY}
    <key>CFBundleIdentifier</key>
    <string>com.omnimouse.studio</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>OmniMouse Studio</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>${VERSION_NUM}</string>
    <key>CFBundleVersion</key>
    <string>${VERSION_NUM}</string>
    <key>LSMinimumSystemVersion</key>
    <string>12.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSPrincipalClass</key>
    <string>NSApplication</string>
</dict>
</plist>
EOF

# Ad-hoc sign so macOS Gatekeeper accepts local launch cleanly
if ! codesign --force --deep --sign - "$STAGE_DIR/$APP_NAME"; then
  echo "Warning: ad-hoc codesign failed; continuing with unsigned app bundle." >&2
fi

# Add /Applications symlink inside DMG for drag-and-drop installation
ln -s /Applications "$STAGE_DIR/Applications"

echo "Building DMG installer: $OUT_DIR/$DMG_NAME"
rm -f "$OUT_DIR/$DMG_NAME"
hdiutil create \
  -volname "OmniMouse Studio ${VERSION_TAG}" \
  -srcfolder "$STAGE_DIR" \
  -ov \
  -format UDZO \
  "$OUT_DIR/$DMG_NAME"

rm -rf "$STAGE_DIR"
echo "Done: $OUT_DIR/$DMG_NAME"
