#!/usr/bin/env bash
# Builds the shared Rust core: the library with its Swift bindings, and the program that asks the assistants.
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"
MACOS_DIR="$(cd -- "$SCRIPT_DIR/.." && pwd -P)"
CORE_DIR="$(cd -- "$MACOS_DIR/../core" && pwd -P)"
OUT_DIR="$MACOS_DIR/.core"
GENERATED_DIR="$MACOS_DIR/Sources/ScreenshotCore/Generated"
LIBRARY="libscreenshot_core.dylib"
ASSISTANTS="screenshot-assistants"

usage() {
    cat <<USAGE
Usage: $(basename "$0") [--host-only]

Builds core/ for arm64 and x86_64 and writes the universal library to
macos/.core/lib, the program that asks the assistants to macos/.core/bin and the
Swift bindings to macos/Sources/ScreenshotCore/Generated.

  --host-only   Build only this Mac's architecture (faster, for development).
USAGE
}

TARGETS=(aarch64-apple-darwin x86_64-apple-darwin)
while [[ $# -gt 0 ]]; do
    case "$1" in
        --host-only)
            [[ "$(uname -m)" == "arm64" ]] && TARGETS=(aarch64-apple-darwin) || TARGETS=(x86_64-apple-darwin)
            shift ;;
        -h|--help) usage; exit 0 ;;
        *) usage >&2; exit 1 ;;
    esac
done

export MACOSX_DEPLOYMENT_TARGET=26.0
cd "$CORE_DIR"
TARGET_DIR="$(cargo metadata --format-version 1 --no-deps | python3 -c 'import json, sys; print(json.load(sys.stdin)["target_directory"])')"

LIBRARIES=()
PROGRAMS=()
for target in "${TARGETS[@]}"; do
    cargo build --release --locked --package screenshot-ffi --target "$target"
    cargo build --profile small --locked --package screenshot-assistants --bin "$ASSISTANTS" --target "$target"
    LIBRARIES+=("$TARGET_DIR/$target/release/$LIBRARY")
    PROGRAMS+=("$TARGET_DIR/$target/small/$ASSISTANTS")
done

mkdir -p "$OUT_DIR/lib" "$OUT_DIR/bin" "$OUT_DIR/uniffi" "$GENERATED_DIR"
lipo -create "${LIBRARIES[@]}" -output "$OUT_DIR/lib/$LIBRARY"
lipo -create "${PROGRAMS[@]}" -output "$OUT_DIR/bin/$ASSISTANTS"

WORK_DIR="$(mktemp -d)"
trap 'rm -rf "$WORK_DIR"' EXIT
cargo run --quiet --release --locked --package bindgen -- generate --library "${LIBRARIES[0]}" --language swift --out-dir "$WORK_DIR"

# Unchanged files keep their timestamps, so an unchanged core does not rebuild the Swift side.
install_if_changed() { cmp -s "$1" "$2" || cp "$1" "$2"; }
install_if_changed "$WORK_DIR/screenshot_core.swift" "$GENERATED_DIR/screenshot_core.swift"
install_if_changed "$WORK_DIR/screenshot_coreFFI.h" "$OUT_DIR/uniffi/screenshot_coreFFI.h"
install_if_changed "$WORK_DIR/screenshot_coreFFI.modulemap" "$OUT_DIR/uniffi/module.modulemap"

echo "Core: $(lipo -archs "$OUT_DIR/lib/$LIBRARY") $(du -h "$OUT_DIR/lib/$LIBRARY" | awk '{print $1}')"
