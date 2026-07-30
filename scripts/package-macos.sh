#!/bin/bash
set -euo pipefail

DIST="dist/macos"
TARGET="${CARGO_TARGET_DIR:-target}"
RELEASE="$TARGET/release"
BUNDLE_VERSION="0.1.0"
BUNDLE_ID="com.gbamusic"

rm -rf "$DIST"
mkdir -p "$DIST"

package_app() {
    local name="$1"
    local display="$2"
    local binary="$3"

    local app="$DIST/$display.app"
    mkdir -p "$app/Contents/MacOS"
    mkdir -p "$app/Contents/Resources"

    cp "$RELEASE/$binary" "$app/Contents/MacOS/$binary"

    cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key>
    <string>$display</string>
    <key>CFBundleDisplayName</key>
    <string>$display</string>
    <key>CFBundleIdentifier</key>
    <string>$BUNDLE_ID.$name</string>
    <key>CFBundleVersion</key>
    <string>$BUNDLE_VERSION</string>
    <key>CFBundleShortVersionString</key>
    <string>$BUNDLE_VERSION</string>
    <key>CFBundleExecutable</key>
    <string>$binary</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleSignature</key>
    <string>????</string>
    <key>NSHighResolutionCapable</key>
    <true/>
</dict>
</plist>
EOF

    echo "  -> $app"
}

echo "Packaging macOS .app bundles..."
package_app "editor" "GBA Music Editor" "gba-music-editor"
package_app "player" "GBA Music Player" "gba-music-player-gui"

# Copy CLI binary as a plain executable
cp "$RELEASE/gba-music-cli" "$DIST/gba-music-cli"
echo "  -> $DIST/gba-music-cli"

echo "Done! Output in $DIST/"
ls -la "$DIST/"
