#!/usr/bin/env bash
# OmniMouse Studio - Linux .deb Installer & Universal .tar.gz Packager
# Usage: ./installers/linux/package_linux.sh <VERSION_TAG> <BINARY_PATH>

set -euo pipefail

VERSION_TAG="${1:-v2.0.0}"
VERSION_NUM="${VERSION_TAG#v}"
BIN_PATH="${2:?Missing Linux binary path}"

OUT_DIR="dist-release"
DEB_STAGE="build-linux-deb"
TAR_STAGE="build-linux-tar/omnimouse-${VERSION_TAG}-linux-x64"

DEB_FILE="$OUT_DIR/omnimouse-${VERSION_TAG}-linux-x64.deb"
TAR_FILE="$OUT_DIR/omnimouse-${VERSION_TAG}-linux-x64.tar.gz"

rm -rf "$DEB_STAGE" "build-linux-tar"
mkdir -p "$OUT_DIR"

# =====================================================================
# 1. Build Debian/Ubuntu .deb package
# =====================================================================
mkdir -p "$DEB_STAGE/DEBIAN"
mkdir -p "$DEB_STAGE/usr/bin"
mkdir -p "$DEB_STAGE/usr/share/applications"
mkdir -p "$DEB_STAGE/usr/share/icons/hicolor/512x512/apps"
mkdir -p "$DEB_STAGE/usr/share/doc/omnimouse"

cp "$BIN_PATH" "$DEB_STAGE/usr/bin/omnimouse"
chmod 755 "$DEB_STAGE/usr/bin/omnimouse"

if [[ -f "assets/omnimouse.png" ]]; then
  cp "assets/omnimouse.png" "$DEB_STAGE/usr/share/icons/hicolor/512x512/apps/omnimouse.png"
fi

cp README.md "$DEB_STAGE/usr/share/doc/omnimouse/README.md" || true
cp OmniMouse_Master_Cheatsheet_Complete.md "$DEB_STAGE/usr/share/doc/omnimouse/" || true
cp LICENSE "$DEB_STAGE/usr/share/doc/omnimouse/LICENSE" || true

cat > "$DEB_STAGE/usr/share/applications/omnimouse.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=OmniMouse Studio
Comment=100% Native Rust Mouse & Cross-Device KVM Engine
Exec=/usr/bin/omnimouse
Icon=omnimouse
Terminal=false
Categories=Utility;Settings;
Keywords=mouse;kvm;remap;scroll;
EOF

INSTALLED_KB=$(du -sk "$DEB_STAGE/usr" | awk '{print $1}')

cat > "$DEB_STAGE/DEBIAN/control" <<EOF
Package: omnimouse
Version: ${VERSION_NUM}
Section: utils
Priority: optional
Architecture: amd64
Installed-Size: ${INSTALLED_KB}
Maintainer: OmniMouse Studio <noreply@github.com>
Depends: libc6, libgl1, libx11-6
Recommends: xdotool
Description: OmniMouse Studio - 100% Native Rust Mouse & Cross-Device KVM Engine
 All-in-one mouse utility combining per-application button remapping,
 kinetic smooth scroll dynamics, cross-device KVM over Wi-Fi/Bluetooth PAN,
 and game bypass with ultra-low memory footprint.
EOF

chmod 755 "$DEB_STAGE/DEBIAN"
dpkg-deb --build --root-owner-group "$DEB_STAGE" "$DEB_FILE"
echo "Created .deb installer: $DEB_FILE"

# =====================================================================
# 2. Build Universal Linux .tar.gz with install.sh & uninstall.sh
# =====================================================================
mkdir -p "$TAR_STAGE"
cp "$BIN_PATH" "$TAR_STAGE/omnimouse"
chmod +x "$TAR_STAGE/omnimouse"
cp "$DEB_STAGE/usr/share/applications/omnimouse.desktop" "$TAR_STAGE/omnimouse.desktop"
if [[ -f "assets/omnimouse.png" ]]; then
  cp "assets/omnimouse.png" "$TAR_STAGE/omnimouse.png"
fi
cp README.md "$TAR_STAGE/README.md" || true
cp LICENSE "$TAR_STAGE/LICENSE" || true

cat > "$TAR_STAGE/install.sh" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
INSTALL_BIN="${HOME}/.local/bin/omnimouse"
DESKTOP_DIR="${HOME}/.local/share/applications"
ICON_DIR="${HOME}/.local/share/icons/hicolor/512x512/apps"

mkdir -p "${HOME}/.local/bin" "$DESKTOP_DIR" "$ICON_DIR"
cp "$SCRIPT_DIR/omnimouse" "$INSTALL_BIN"
chmod +x "$INSTALL_BIN"

if [[ -f "$SCRIPT_DIR/omnimouse.png" ]]; then
  cp "$SCRIPT_DIR/omnimouse.png" "$ICON_DIR/omnimouse.png"
fi

ESCAPED_BIN="${INSTALL_BIN//\\/\\\\}"
ESCAPED_BIN="${ESCAPED_BIN//\"/\\\"}"
awk -v exec_line="Exec=\"$ESCAPED_BIN\"" '/^Exec=/ { print exec_line; next } { print }' \
  "$SCRIPT_DIR/omnimouse.desktop" > "$DESKTOP_DIR/omnimouse.desktop"

echo "OmniMouse Studio installed successfully!"
echo "Binary  : $INSTALL_BIN"
echo "Launcher: $DESKTOP_DIR/omnimouse.desktop"
echo "Run 'omnimouse' or launch from your application menu."
EOF
chmod +x "$TAR_STAGE/install.sh"

cat > "$TAR_STAGE/uninstall.sh" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
AUTOSTART_DIR="${XDG_CONFIG_HOME:-${HOME}/.config}/autostart"
rm -f "${HOME}/.local/bin/omnimouse" \
      "${HOME}/.local/share/applications/omnimouse.desktop" \
      "${HOME}/.local/share/icons/hicolor/512x512/apps/omnimouse.png" \
      "${AUTOSTART_DIR}/omnimouse.desktop"
echo "OmniMouse Studio has been uninstalled."
EOF
chmod +x "$TAR_STAGE/uninstall.sh"

tar -czf "$TAR_FILE" -C "build-linux-tar" "omnimouse-${VERSION_TAG}-linux-x64"
echo "Created universal tarball: $TAR_FILE"

rm -rf "$DEB_STAGE" "build-linux-tar"
