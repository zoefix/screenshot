#!/usr/bin/env bash
# Compiles Screenshot.icon (edit it with Icon Composer) into the files the app bundles carry.
set -euo pipefail

ICON_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"
WORK_DIR="$(mktemp -d)"
trap 'rm -rf "$WORK_DIR"' EXIT

xcrun actool "$ICON_DIR/Screenshot.icon" --compile "$WORK_DIR" --app-icon Screenshot --platform macosx \
    --minimum-deployment-target 26.0 --output-partial-info-plist "$WORK_DIR/partial.plist" --output-format human-readable-text >/dev/null

"$ICON_DIR/pack-icns.py" "$WORK_DIR/Screenshot.icns"
install -m 644 "$WORK_DIR/Assets.car" "$WORK_DIR/Screenshot.icns" "$ICON_DIR/"

COMPOSER="$(xcode-select -p)/../Applications/Icon Composer.app/Contents/Executables/ictool"
"$COMPOSER" "$ICON_DIR/Screenshot.icon" --export-image --output-file "$ICON_DIR/icon-1024.png" \
    --platform macOS --rendition Default --width 512 --height 512 --scale 2 >/dev/null
echo "Wrote Assets.car, Screenshot.icns and icon-1024.png"
