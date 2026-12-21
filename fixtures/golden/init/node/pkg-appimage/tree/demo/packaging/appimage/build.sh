#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
APPDIR="$ROOT/build/AppDir"
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" "$ROOT/dist"
cp "$ROOT/packaging/appimage/AppRun" "$APPDIR/AppRun"
chmod +x "$APPDIR/AppRun"
cp "$ROOT/packaging/appimage/app" "$APPDIR/usr/bin/app"
chmod +x "$APPDIR/usr/bin/app"
cp "$ROOT/packaging/appimage/demo.desktop" "$APPDIR/demo.desktop"
python3 - "$APPDIR/demo.png" <<'PY'
import struct, zlib, sys
path = sys.argv[1]
w = h = 1
raw = b"\x00" + b"\xff\xff\xff\xff"
def chunk(t, d):
    return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xffffffff)
png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b"")
open(path, "wb").write(png)
PY
export ARCH="${ARCH:-x86_64}"
appimagetool "$APPDIR" "$ROOT/dist/demo.AppImage"
