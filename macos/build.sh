#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

VERSION="$(grep -m1 '^version = ' Cargo.toml | sed 's/version = "\(.*\)"/\1/')"
TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT_DIR/target}"
DIST="$ROOT_DIR/dist"
BUILD_TMP="$DIST/macos-build"
STAGE_DIR="$DIST/CADThumb-macOS"
APP_DIR="$STAGE_DIR/CADThumb.app"
EXT_DIR="$APP_DIR/Contents/PlugIns/CADThumbQuickLook.appex"

rm -rf "$BUILD_TMP" "$STAGE_DIR" "$DIST/CADThumb.app"
mkdir -p "$BUILD_TMP" \
         "$APP_DIR/Contents/MacOS" \
         "$APP_DIR/Contents/Resources" \
         "$EXT_DIR/Contents/MacOS"

echo "==> Building Rust FFI static library (arm64 + x86_64)..."
cargo build --release -p cadthumb-ffi --target aarch64-apple-darwin
cargo build --release -p cadthumb-ffi --target x86_64-apple-darwin

lipo -create \
  "$TARGET_DIR/aarch64-apple-darwin/release/libcadthumb_ffi.a" \
  "$TARGET_DIR/x86_64-apple-darwin/release/libcadthumb_ffi.a" \
  -output "$BUILD_TMP/libcadthumb_ffi.a"

SDK_PATH="$(xcrun --show-sdk-path)"

echo "==> Building Quick Look Thumbnail Extension (arm64 + x86_64)..."
for ARCH in arm64 x86_64; do
  swiftc \
    -O \
    -parse-as-library \
    -application-extension \
    -module-name CADThumbQuickLook \
    -target "${ARCH}-apple-macos12.0" \
    -sdk "$SDK_PATH" \
    -import-objc-header "$ROOT_DIR/crates/ffi/include/cadthumb.h" \
    "$ROOT_DIR/macos/QuickLookExtension/ThumbnailProvider.swift" \
    "$BUILD_TMP/libcadthumb_ffi.a" \
    -framework Foundation \
    -framework AppKit \
    -framework CoreGraphics \
    -framework QuickLookThumbnailing \
    -Xlinker -e -Xlinker _NSExtensionMain \
    -o "$BUILD_TMP/CADThumbQuickLook_${ARCH}"
done

lipo -create \
  "$BUILD_TMP/CADThumbQuickLook_arm64" \
  "$BUILD_TMP/CADThumbQuickLook_x86_64" \
  -output "$EXT_DIR/Contents/MacOS/CADThumbQuickLook"

echo "==> Building host CADThumb.app with WKWebView GUI (arm64 + x86_64)..."
for ARCH in arm64 x86_64; do
  swiftc \
    -O \
    -target "${ARCH}-apple-macos12.0" \
    -sdk "$SDK_PATH" \
    -import-objc-header "$ROOT_DIR/crates/ffi/include/cadthumb.h" \
    "$ROOT_DIR/macos/App/main.swift" \
    "$BUILD_TMP/libcadthumb_ffi.a" \
    -framework AppKit \
    -framework WebKit \
    -o "$BUILD_TMP/CADThumb_${ARCH}"
done

lipo -create \
  "$BUILD_TMP/CADThumb_arm64" \
  "$BUILD_TMP/CADThumb_x86_64" \
  -output "$APP_DIR/Contents/MacOS/CADThumb"

echo "==> Copying UI resources and generating CADThumb.icns..."
cp "$ROOT_DIR/crates/setup/src/ui.html" "$APP_DIR/Contents/Resources/ui.html"
cp "$ROOT_DIR/assets/CADThumb.png" "$APP_DIR/Contents/Resources/CADThumb.png"

ICONSET="$BUILD_TMP/CADThumb.iconset"
mkdir -p "$ICONSET"
for sz in 16 32 128 256 512; do
  sips -z "$sz" "$sz" "$ROOT_DIR/assets/CADThumb.png" --out "$ICONSET/icon_${sz}x${sz}.png" >/dev/null
  sz2=$((sz * 2))
  sips -z "$sz2" "$sz2" "$ROOT_DIR/assets/CADThumb.png" --out "$ICONSET/icon_${sz}x${sz}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$APP_DIR/Contents/Resources/CADThumb.icns"

sed "s/__VERSION__/${VERSION}/g" "$ROOT_DIR/macos/QuickLookExtension/Info.plist" > "$EXT_DIR/Contents/Info.plist"
sed "s/__VERSION__/${VERSION}/g" "$ROOT_DIR/macos/App/Info.plist" > "$APP_DIR/Contents/Info.plist"

echo "==> Ad-hoc code signing bundle..."
codesign --force --sign - \
  --entitlements "$ROOT_DIR/macos/QuickLookExtension/CADThumbQuickLook.entitlements" \
  "$EXT_DIR"
codesign --force --sign - "$APP_DIR"
codesign --verify --deep --strict --verbose=2 "$APP_DIR"

cp "$ROOT_DIR/macos/README_macOS.txt" "$STAGE_DIR/README_macOS.txt"

ZIP_OUT="$DIST/CADThumb-macOS-universal.zip"
rm -f "$ZIP_OUT"
ditto -c -k --keepParent "$STAGE_DIR" "$ZIP_OUT"
rm -rf "$BUILD_TMP"

echo "Built: $ZIP_OUT"
