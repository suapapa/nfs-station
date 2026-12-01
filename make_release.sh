#!/bin/bash
set -euo pipefail

RAW_VERSION="${1:-$(awk -F'"' '/^version = / { print $2; exit }' Cargo.toml)}"
CLEAN_VERSION="${RAW_VERSION#v}"
RELEASE_DIR="release"
APP_NAME="NFS Station.app"
ZIP_NAME="nfs-station-$RAW_VERSION.zip"
PROJECT_ROOT="$(cd "$(dirname "$0")" && pwd)"
cd "$PROJECT_ROOT"

make app VERSION="$CLEAN_VERSION" RELEASE_DIR="$RELEASE_DIR"

rm -f "$RELEASE_DIR/$ZIP_NAME"
ditto -c -k --keepParent "$RELEASE_DIR/$APP_NAME" "$RELEASE_DIR/$ZIP_NAME"

echo "Packaged:"
echo "  App: $PROJECT_ROOT/$RELEASE_DIR/$APP_NAME"
echo "  Zip: $PROJECT_ROOT/$RELEASE_DIR/$ZIP_NAME"
