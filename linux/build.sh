#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

VERSION="$(grep -m1 '^version = ' Cargo.toml | sed 's/version = "\(.*\)"/\1/')"
ARCH="$(uname -m)"
if [[ "$ARCH" == "x86_64" ]]; then
  ARCH_LABEL="x64"
  DEB_ARCH="amd64"
elif [[ "$ARCH" == "aarch64" ]]; then
  ARCH_LABEL="arm64"
  DEB_ARCH="arm64"
else
  ARCH_LABEL="$ARCH"
  DEB_ARCH="$ARCH"
fi

cargo build --release -p cadthumb-thumbnailer -p cadthumb-setup

TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT_DIR/target}"
BIN_THUMB="$TARGET_DIR/release/cadthumb-thumbnailer"
BIN_SETUP="$TARGET_DIR/release/CADThumb-Setup"
DIST="$ROOT_DIR/dist"
STAGE="$DIST/CADThumb-Linux-${ARCH_LABEL}"

rm -rf "$STAGE"
mkdir -p "$STAGE"

install -m 755 "$BIN_THUMB" "$STAGE/cadthumb-thumbnailer"
install -m 755 "$BIN_SETUP" "$STAGE/cadthumb-setup"
install -m 755 "$ROOT_DIR/linux/install.sh" "$STAGE/install.sh"
install -m 755 "$ROOT_DIR/linux/uninstall.sh" "$STAGE/uninstall.sh"
install -m 644 "$ROOT_DIR/linux/cadthumb.thumbnailer" "$STAGE/cadthumb.thumbnailer"
install -m 644 "$ROOT_DIR/linux/cadthumb-mime.xml" "$STAGE/cadthumb-mime.xml"
install -m 644 "$ROOT_DIR/linux/cadthumb.desktop" "$STAGE/cadthumb.desktop"
install -m 644 "$ROOT_DIR/assets/CADThumb.png" "$STAGE/cadthumb.png"
install -m 644 "$ROOT_DIR/LICENSE" "$STAGE/LICENSE"
install -m 644 "$ROOT_DIR/README.md" "$STAGE/README.md"

TAR_OUT="$DIST/CADThumb-Linux-${ARCH_LABEL}.tar.gz"
rm -f "$TAR_OUT"
tar -C "$DIST" -czf "$TAR_OUT" "CADThumb-Linux-${ARCH_LABEL}"
rm -rf "$STAGE"

echo "Built: $TAR_OUT"

# Also build .deb package when dpkg-deb is available
if command -v dpkg-deb >/dev/null 2>&1; then
  DEB_ROOT="$DIST/deb-stage"
  rm -rf "$DEB_ROOT"
  mkdir -p "$DEB_ROOT/DEBIAN" \
           "$DEB_ROOT/usr/bin" \
           "$DEB_ROOT/usr/share/thumbnailers" \
           "$DEB_ROOT/usr/share/mime/packages" \
           "$DEB_ROOT/usr/share/applications" \
           "$DEB_ROOT/usr/share/icons/hicolor/256x256/apps" \
           "$DEB_ROOT/usr/share/doc/cadthumb"

  install -m 755 "$BIN_THUMB" "$DEB_ROOT/usr/bin/cadthumb-thumbnailer"
  install -m 755 "$BIN_SETUP" "$DEB_ROOT/usr/bin/cadthumb-setup"
  sed "s|^TryExec=.*|TryExec=/usr/bin/cadthumb-thumbnailer|; s|^Exec=.*|Exec=/usr/bin/cadthumb-thumbnailer -s %s %i %o|" \
    "$ROOT_DIR/linux/cadthumb.thumbnailer" > "$DEB_ROOT/usr/share/thumbnailers/cadthumb.thumbnailer"
  install -m 644 "$ROOT_DIR/linux/cadthumb-mime.xml" "$DEB_ROOT/usr/share/mime/packages/cadthumb-mime.xml"
  sed "s|^Exec=.*|Exec=/usr/bin/cadthumb-setup|" "$ROOT_DIR/linux/cadthumb.desktop" > "$DEB_ROOT/usr/share/applications/cadthumb.desktop"
  install -m 644 "$ROOT_DIR/assets/CADThumb.png" "$DEB_ROOT/usr/share/icons/hicolor/256x256/apps/cadthumb.png"
  install -m 644 "$ROOT_DIR/LICENSE" "$DEB_ROOT/usr/share/doc/cadthumb/copyright"

  cat > "$DEB_ROOT/DEBIAN/control" <<EOF
Package: cadthumb
Version: ${VERSION}
Section: graphics
Priority: optional
Architecture: ${DEB_ARCH}
Maintainer: CADThumb Contributors
Recommends: libwebkit2gtk-4.1-0
Description: Fast, native Rust 3D & CAD thumbnailer and settings GUI for Linux
 Generates thumbnails for 22 3D/CAD formats (STL, 3MF, STEP, OBJ, PLY, AMF,
 OFF, G-code, BGCODE, glTF/GLB/VRM, DXF, SolidCraft, FreeCAD, Fusion 360,
 Blender, SOLIDWORKS) via XDG thumbnailer specification, with a modern GUI.
EOF

  cat > "$DEB_ROOT/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
if command -v update-mime-database >/dev/null 2>&1; then
  update-mime-database /usr/share/mime || true
fi
EOF
  chmod 755 "$DEB_ROOT/DEBIAN/postinst"

  cat > "$DEB_ROOT/DEBIAN/postrm" <<'EOF'
#!/bin/sh
set -e
if command -v update-mime-database >/dev/null 2>&1; then
  update-mime-database /usr/share/mime || true
fi
EOF
  chmod 755 "$DEB_ROOT/DEBIAN/postrm"

  DEB_OUT="$DIST/cadthumb_${VERSION}_${DEB_ARCH}.deb"
  dpkg-deb --build --root-owner-group "$DEB_ROOT" "$DEB_OUT"
  rm -rf "$DEB_ROOT"
  echo "Built: $DEB_OUT"
fi
