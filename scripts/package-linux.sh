#!/bin/bash
set -euo pipefail

DIST="dist/linux"
TARGET="${CARGO_TARGET_DIR:-target}"
RELEASE="$TARGET/release"
VERSION="0.1.0"

if [ -d "$TARGET/x86_64-unknown-linux-gnu/release" ]; then
    RELEASE="$TARGET/x86_64-unknown-linux-gnu/release"
fi

rm -rf "$DIST"
mkdir -p "$DIST"

# Check if any binaries exist
if [ ! -f "$RELEASE/gba-music-editor" ] && [ ! -f "$RELEASE/gba-music-editor.exe" ]; then
    echo "No Linux binaries found in $RELEASE — skipping"
    exit 0
fi

package_appimage() {
    local name="$1"
    local display="$2"
    local binary="$3"

    local appdir="$DIST/$name.AppDir"
    mkdir -p "$appdir/usr/bin"
    mkdir -p "$appdir/usr/share/icons/hicolor/256x256/apps"
    mkdir -p "$appdir/usr/share/applications"

    cp "$RELEASE/$binary" "$appdir/usr/bin/$binary"

    cat > "$appdir/usr/share/applications/$name.desktop" <<EOF
[Desktop Entry]
Name=$display
Exec=$binary
Type=Application
Categories=Audio;Music;
Terminal=false
EOF

    # Create minimal AppRun
    cat > "$appdir/AppRun" <<'APPRUN'
#!/bin/bash
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/'"$binary"'" "$@"
APPRUN
    chmod +x "$appdir/AppRun"

    # Generate a simple icon placeholder (16x16 white PNG)
    if command -v convert &>/dev/null; then
        convert -size 256x256 xc:'#303050' -fill '#a0c0ff' -font Helvetica -pointsize 80 -gravity center -annotate 0 "$display" "$appdir/usr/share/icons/hicolor/256x256/apps/$name.png" 2>/dev/null || true
        convert -size 256x256 xc:'#303050' -fill '#a0c0ff' -font Helvetica -pointsize 80 -gravity center -annotate 0 "$display" "$appdir/$name.png" 2>/dev/null || true
    fi

    if command -v appimagetool &>/dev/null; then
        appimagetool "$appdir" "$DIST/$display-$VERSION-x86_64.AppImage"
        echo "  -> $DIST/$display-$VERSION-x86_64.AppImage"
        rm -rf "$appdir"
    else
        echo "  -> $appdir (AppImageTool not found, skipping compression)"
        echo "  Install appimagetool to generate .AppImage: https://github.com/AppImage/AppImageKit"
    fi
}

echo "Packaging Linux AppImages..."
package_appimage "gba-music-editor" "GBA Music Editor" "gba-music-editor"
package_appimage "gba-music-player-gui" "GBA Music Player" "gba-music-player-gui"

# CLI binary
cp "$RELEASE/gba-music-cli" "$DIST/gba-music-cli"
chmod +x "$DIST/gba-music-cli"
echo "  -> $DIST/gba-music-cli"

echo "Done! Output in $DIST/"
ls -la "$DIST/"
