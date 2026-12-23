#!/usr/bin/env bash
set -euo pipefail

VERSION="${1:?version}"
OUT="${2:-dist}"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
APPDIR="$ROOT/target/AppDir"
TOOL="$ROOT/target/appimagetool-x86_64.AppImage"
RUNTIME="$ROOT/target/runtime-x86_64"

rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" \
  "$APPDIR/usr/share/applications" \
  "$APPDIR/usr/share/icons/hicolor/256x256/apps" \
  "$OUT"
install -m755 "$ROOT/target/release/scratch2rust" "$APPDIR/usr/bin/scratch2rust"
install -m644 "$ROOT/packaging/linux/scratch2rust.desktop" "$APPDIR/usr/share/applications/scratch2rust.desktop"
install -m644 "$ROOT/packaging/linux/scratch2rust.desktop" "$APPDIR/scratch2rust.desktop"
rsvg-convert -w 256 -h 256 "$ROOT/packaging/linux/scratch2rust.svg" -o "$APPDIR/scratch2rust.png"
install -m644 "$APPDIR/scratch2rust.png" "$APPDIR/usr/share/icons/hicolor/256x256/apps/scratch2rust.png"
ln -sf usr/bin/scratch2rust "$APPDIR/AppRun"

if [ ! -x "$TOOL" ]; then
  curl -fsSL -o "$TOOL" \
    https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
  chmod +x "$TOOL"
fi
if [ ! -f "$RUNTIME" ]; then
  curl -fsSL -o "$RUNTIME" \
    https://github.com/AppImage/type2-runtime/releases/download/continuous/runtime-x86_64
fi

ARCH=x86_64 "$TOOL" --appimage-extract-and-run --no-appstream --runtime-file "$RUNTIME" \
  "$APPDIR" "$OUT/scratch2rust-$VERSION-linux-x86_64.AppImage"
