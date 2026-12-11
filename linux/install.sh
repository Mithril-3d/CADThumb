#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

if [[ "${1:-}" == "--system" ]]; then
  BIN_DIR="/usr/local/bin"
  THUMB_DIR="/usr/share/thumbnailers"
  MIME_DIR="/usr/share/mime"
else
  BIN_DIR="${HOME}/.local/bin"
  THUMB_DIR="${XDG_DATA_HOME:-${HOME}/.local/share}/thumbnailers"
  MIME_DIR="${XDG_DATA_HOME:-${HOME}/.local/share}/mime"
fi

mkdir -p "$BIN_DIR" "$THUMB_DIR" "$MIME_DIR/packages"

install -m 755 "$SCRIPT_DIR/cadthumb-thumbnailer" "$BIN_DIR/cadthumb-thumbnailer"
sed "s|^TryExec=.*|TryExec=$BIN_DIR/cadthumb-thumbnailer|; s|^Exec=.*|Exec=$BIN_DIR/cadthumb-thumbnailer -s %s %i %o|" \
  "$SCRIPT_DIR/cadthumb.thumbnailer" > "$THUMB_DIR/cadthumb.thumbnailer"
install -m 644 "$SCRIPT_DIR/cadthumb-mime.xml" "$MIME_DIR/packages/cadthumb-mime.xml"

if command -v update-mime-database >/dev/null 2>&1; then
  update-mime-database "$MIME_DIR"
fi

# Clear failed thumbnail cache so existing folders regenerate immediately
rm -rf "${XDG_CACHE_HOME:-${HOME}/.cache}/thumbnails/fail" 2>/dev/null || true

echo "CADThumb installed to $BIN_DIR"
echo "Thumbnailer: $THUMB_DIR/cadthumb.thumbnailer"
echo "MIME types:  $MIME_DIR/packages/cadthumb-mime.xml"
echo "Optional config: ${XDG_CONFIG_HOME:-${HOME}/.config}/cadthumb/config.ini"
