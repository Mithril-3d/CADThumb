#!/usr/bin/env bash
set -euo pipefail

if [[ "${1:-}" == "--system" ]]; then
  BIN_DIR="/usr/local/bin"
  THUMB_DIR="/usr/share/thumbnailers"
  MIME_DIR="/usr/share/mime"
else
  BIN_DIR="${HOME}/.local/bin"
  THUMB_DIR="${XDG_DATA_HOME:-${HOME}/.local/share}/thumbnailers"
  MIME_DIR="${XDG_DATA_HOME:-${HOME}/.local/share}/mime"
fi

rm -f "$BIN_DIR/cadthumb-thumbnailer"
rm -f "$THUMB_DIR/cadthumb.thumbnailer"
rm -f "$MIME_DIR/packages/cadthumb-mime.xml"

if command -v update-mime-database >/dev/null 2>&1 && [[ -d "$MIME_DIR" ]]; then
  update-mime-database "$MIME_DIR"
fi

echo "CADThumb uninstalled."
