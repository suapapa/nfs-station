#!/bin/bash
set -euo pipefail

VERSION="${1:-dev}"
APP_NAME="NFS Station.app"
BIN_NAME="nfs-station"
RELEASE_DIR="release"
PROJECT_ROOT="$(cd "$(dirname "$0")" && pwd)"
cd "$PROJECT_ROOT"

echo "Building release binary..."
cargo build --release

APP_DIR="$RELEASE_DIR/$APP_NAME"
CONTENTS_DIR="$APP_DIR/Contents"
MACOS_DIR="$CONTENTS_DIR/MacOS"
RESOURCES_DIR="$CONTENTS_DIR/Resources"

rm -rf "$APP_DIR"
mkdir -p "$MACOS_DIR" "$RESOURCES_DIR"

cp "target/release/$BIN_NAME" "$MACOS_DIR/$BIN_NAME"
chmod +x "$MACOS_DIR/$BIN_NAME"

# Build AppIcon.icns from assets/icon.png using macOS sips + iconutil
if [ -f "assets/icon.png" ]; then
  ICONSET_DIR="$(mktemp -d)/AppIcon.iconset"
  mkdir -p "$ICONSET_DIR"
  sips -z 16 16     assets/icon.png --out "$ICONSET_DIR/icon_16x16.png"      >/dev/null
  sips -z 32 32     assets/icon.png --out "$ICONSET_DIR/icon_16x16@2x.png"   >/dev/null
  sips -z 32 32     assets/icon.png --out "$ICONSET_DIR/icon_32x32.png"      >/dev/null
  sips -z 64 64     assets/icon.png --out "$ICONSET_DIR/icon_32x32@2x.png"   >/dev/null
  sips -z 128 128   assets/icon.png --out "$ICONSET_DIR/icon_128x128.png"    >/dev/null
  sips -z 256 256   assets/icon.png --out "$ICONSET_DIR/icon_128x128@2x.png" >/dev/null
  sips -z 256 256   assets/icon.png --out "$ICONSET_DIR/icon_256x256.png"    >/dev/null
  sips -z 512 512   assets/icon.png --out "$ICONSET_DIR/icon_256x256@2x.png" >/dev/null
  sips -z 512 512   assets/icon.png --out "$ICONSET_DIR/icon_512x512.png"    >/dev/null
  sips -z 1024 1024 assets/icon.png --out "$ICONSET_DIR/icon_512x512@2x.png" >/dev/null
  iconutil -c icns "$ICONSET_DIR" -o "$RESOURCES_DIR/AppIcon.icns"
  rm -rf "$(dirname "$ICONSET_DIR")"
fi

cat > "$CONTENTS_DIR/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key>
  <string>en</string>
  <key>CFBundleDisplayName</key>
  <string>NFS Station</string>
  <key>CFBundleExecutable</key>
  <string>$BIN_NAME</string>
  <key>CFBundleIconFile</key>
  <string>AppIcon</string>
  <key>CFBundleIdentifier</key>
  <string>com.suapapa.nfs-station</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>CFBundleName</key>
  <string>NFS Station</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>$VERSION</string>
  <key>CFBundleVersion</key>
  <string>$VERSION</string>
  <key>LSMinimumSystemVersion</key>
  <string>13.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
  <key>NSPrincipalClass</key>
  <string>NSApplication</string>
</dict>
</plist>
EOF

ZIP_NAME="nfs-station-$VERSION.zip"
rm -f "$RELEASE_DIR/$ZIP_NAME"
(cd "$RELEASE_DIR" && zip -qr "$ZIP_NAME" "$APP_NAME")

echo "Packaged:"
echo "  App: $PROJECT_ROOT/$APP_DIR"
echo "  Zip: $PROJECT_ROOT/$RELEASE_DIR/$ZIP_NAME"
