#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

if [[ "${1:-}" == "--system" ]]; then
  BIN_DIR="/usr/local/bin"
  DATA_DIR="/usr/share"
else
  BIN_DIR="${HOME}/.local/bin"
  DATA_DIR="${XDG_DATA_HOME:-${HOME}/.local/share}"
fi

THUMB_DIR="$DATA_DIR/thumbnailers"
MIME_DIR="$DATA_DIR/mime"
APP_DIR="$DATA_DIR/applications"
ICON_DIR="$DATA_DIR/icons/hicolor/256x256/apps"

mkdir -p "$BIN_DIR" "$THUMB_DIR" "$MIME_DIR/packages" "$APP_DIR" "$ICON_DIR"

install -m 755 "$SCRIPT_DIR/cadthumb-thumbnailer" "$BIN_DIR/cadthumb-thumbnailer"
if [[ -f "$SCRIPT_DIR/cadthumb-setup" ]]; then
  install -m 755 "$SCRIPT_DIR/cadthumb-setup" "$BIN_DIR/cadthumb-setup"
  sed "s|^Exec=.*|Exec=$BIN_DIR/cadthumb-setup|" "$SCRIPT_DIR/cadthumb.desktop" > "$APP_DIR/cadthumb.desktop"
fi
if [[ -f "$SCRIPT_DIR/cadthumb.png" ]]; then
  install -m 644 "$SCRIPT_DIR/cadthumb.png" "$ICON_DIR/cadthumb.png"
fi

sed "s|^TryExec=.*|TryExec=$BIN_DIR/cadthumb-thumbnailer|; s|^Exec=.*|Exec=$BIN_DIR/cadthumb-thumbnailer -s %s %i %o|" \
  "$SCRIPT_DIR/cadthumb.thumbnailer" > "$THUMB_DIR/cadthumb.thumbnailer"
install -m 644 "$SCRIPT_DIR/cadthumb-mime.xml" "$MIME_DIR/packages/cadthumb-mime.xml"

if command -v update-mime-database >/dev/null 2>&1; then
  update-mime-database "$MIME_DIR"
fi

# Clear failed thumbnail cache so existing folders regenerate immediately
rm -rf "${XDG_CACHE_HOME:-${HOME}/.cache}/thumbnails/fail" 2>/dev/null || true

echo "CADThumb installed to $BIN_DIR"
echo "Run '$BIN_DIR/cadthumb-setup' (or launch CADThumb from your app menu) to configure extensions & colors."
