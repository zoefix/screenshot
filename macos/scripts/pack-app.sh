#!/usr/bin/env bash
# Packs a signed app into the archive that the installer and the updater expect, and proves that it survives.
set -euo pipefail

if [[ $# -ne 2 || ! -d "$1/Contents" || "$2" != *.zip ]]; then
    echo "Usage: $(basename "$0") <path to the app> <path of the zip>" >&2
    exit 64
fi

APP="$(cd -- "$1" && pwd -P)"
mkdir -p "$(dirname -- "$2")"
ZIP="$(cd -- "$(dirname -- "$2")" && pwd -P)/$(basename -- "$2")"

if [[ -n "$(find "$APP" -type l)" ]]; then
    echo "error: The app has symbolic links, which the installer refuses." >&2
    exit 1
fi

rm -f "$ZIP"
# Extended attributes would become ._ files, which break the signature once unpacked.
ditto -c -k --norsrc --noextattr --noacl --keepParent "$APP" "$ZIP"

CHECK_DIR="$ZIP.check"
rm -rf "$CHECK_DIR"
trap 'rm -rf "$CHECK_DIR"' EXIT
ditto -x -k "$ZIP" "$CHECK_DIR"
codesign --verify --deep --strict "$CHECK_DIR/$(basename -- "$APP")"
