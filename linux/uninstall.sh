#!/usr/bin/env bash
set -euo pipefail

if [[ "${1:-}" == "--system" ]]; then
  BIN_DIR="/usr/local/bin"
  DATA_DIR="/usr/share"
else
  BIN_DIR="${HOME}/.local/bin"
  DATA_DIR="${XDG_DATA_HOME:-${HOME}/.local/share}"
fi

rm -f "$BIN_DIR/cadthumb-thumbnailer"
rm -f "$BIN_DIR/cadthumb-setup"
rm -f "$DATA_DIR/thumbnailers/cadthumb.thumbnailer"
rm -f "$DATA_DIR/mime/packages/cadthumb-mime.xml"
rm -f "$DATA_DIR/applications/cadthumb.desktop"
rm -f "$DATA_DIR/icons/hicolor/256x256/apps/cadthumb.png"

if command -v update-mime-database >/dev/null 2>&1 && [[ -d "$DATA_DIR/mime" ]]; then
  update-mime-database "$DATA_DIR/mime"
fi

echo "CADThumb uninstalled."
