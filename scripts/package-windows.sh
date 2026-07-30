#!/bin/bash
set -euo pipefail

DIST="dist/windows"
TARGET="${CARGO_TARGET_DIR:-target}"
RELEASE="$TARGET/release"

# Check cross-compile dir first, then native
if [ -d "$TARGET/x86_64-pc-windows-gnu/release" ]; then
    RELEASE="$TARGET/x86_64-pc-windows-gnu/release"
fi

rm -rf "$DIST"
mkdir -p "$DIST"

echo "Packaging Windows executables from $RELEASE..."

for binary in gba-music-editor gba-music-player-gui gba-music-cli; do
    if [ -f "$RELEASE/$binary.exe" ]; then
        cp "$RELEASE/$binary.exe" "$DIST/"
        echo "  -> $DIST/$binary.exe"
    elif [ -f "$RELEASE/$binary" ]; then
        cp "$RELEASE/$binary" "$DIST/$binary.exe"
        echo "  -> $DIST/$binary.exe (from native binary)"
    else
        echo "  [SKIP] $binary not found"
    fi
done

ls -la "$DIST/"
echo "Done: $DIST/"
