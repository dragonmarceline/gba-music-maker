#!/bin/bash
set -euo pipefail

DIST="dist/windows"
RELEASE="target/release"

rm -rf "$DIST"
mkdir -p "$DIST"

echo "Packaging Windows executables..."

# Just copy the .exe files (assumes cross-compiled)
for binary in gba-music-editor gba-music-player-gui gba-music-cli; do
    if [ -f "$RELEASE/$binary.exe" ]; then
        cp "$RELEASE/$binary.exe" "$DIST/"
        echo "  -> $DIST/$binary.exe"
    elif [ -f "$RELEASE/$binary" ]; then
        cp "$RELEASE/$binary" "$DIST/$binary.exe"
        echo "  -> $DIST/$binary.exe (from native binary, re-cross-compile for proper Windows .exe)"
    else
        echo "  [SKIP] $binary not found in $RELEASE"
    fi
done

echo ""
echo "Done! Output in $DIST/"
ls -la "$DIST/"
echo ""
echo "Note: For proper Windows .exe files, cross-compile first:"
echo "  rustup target add x86_64-pc-windows-gnu"
echo "  cargo build --release --target x86_64-pc-windows-gnu"
