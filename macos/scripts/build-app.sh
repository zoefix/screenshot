#!/usr/bin/env bash
# Builds Screenshot.app, universal and signed, and packs it into Screenshot-macOS.zip.
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"
MACOS_DIR="$(cd -- "$SCRIPT_DIR/.." && pwd -P)"
REPO_ROOT="$(cd -- "$MACOS_DIR/.." && pwd -P)"

ZIP_NAME="Screenshot-macOS.zip"
TEMPLATES="$MACOS_DIR/Resources"
ICONS=("$REPO_ROOT/assets/icon/Assets.car" "$REPO_ROOT/assets/icon/Screenshot.icns")
SCRATCH_PATH="$MACOS_DIR/.build/app"
STAGE_DIR="$MACOS_DIR/.build/app-stage"
LINK_DIR="$MACOS_DIR/.build/app-linked"
PRODUCTS=(Screenshot ScreenshotStudio ScreenshotUpdater Encoder Reader Recorder)
# For Shortcuts and Control Center. It shares nothing with the others.
CONTROLS="Controls"
# What all programs share: the core, and the Swift side of it.
CORE_LIBRARY="libscreenshot_core.dylib"
KIT_LIBRARY="libScreenshotKit.dylib"
CORE_DIR="$MACOS_DIR/.core"
# Asks the assistants on this Mac. It is written in Rust alone and needs nothing but the system.
ASSISTANTS="screenshot-assistants"
SIZE_LIMIT=30000000

usage() {
    cat <<USAGE
Usage: $(basename "$0") [options]

Builds the shared core and a release of every program, puts them together as
Screenshot.app, signs it and packs it into $ZIP_NAME.

Options:
  --version X.Y.Z   Version of the app (default: the VERSION file).
  --build N         CFBundleVersion (default: the version).
  --output DIR      Where the app and the zip go (default: <repo>/dist).
  --host-only       Build only for this Mac's processor, which is faster.
  --no-zip          Leave out the zip.
  -h, --help        Show this help.

Environment:
  SCREENSHOT_SIGN_IDENTITY   Name or SHA-1 of the signing certificate in the
                             keychain. Without it the app is signed ad hoc.
USAGE
}

if [[ -t 1 ]]; then BOLD=$'\033[1m' BLUE=$'\033[1;34m' RESET=$'\033[0m'; else BOLD="" BLUE="" RESET=""; fi
if [[ -t 2 ]]; then RED=$'\033[1;31m' ERESET=$'\033[0m'; else RED="" ERESET=""; fi

step() { printf '%s==>%s %s%s%s\n' "$BLUE" "$RESET" "$BOLD" "$*" "$RESET"; }
info() { printf '    %s\n' "$*"; }
die() {
    printf '%serror:%s %s\n' "$RED" "$ERESET" "$1" >&2
    if [[ $# -gt 1 ]]; then printf '       %s\n' "${@:2}" >&2; fi
    exit 1
}
need_value() {
    [[ $# -ge 2 && -n "$2" && "$2" != --* ]] || die "$1 needs a value." "Run with --help for usage."
}

VERSION=""
BUILD_NUMBER=""
OUTPUT_DIR="$REPO_ROOT/dist"
ARCHS=(arm64 x86_64)
CORE_FLAGS=()
MAKE_ZIP=1

while [[ $# -gt 0 ]]; do
    case "$1" in
        --version) need_value "$@"; VERSION="$2"; shift 2 ;;
        --build) need_value "$@"; BUILD_NUMBER="$2"; shift 2 ;;
        --output) need_value "$@"; OUTPUT_DIR="$2"; shift 2 ;;
        --host-only) ARCHS=("$(uname -m)"); CORE_FLAGS=(--host-only); shift ;;
        --no-zip) MAKE_ZIP=0; shift ;;
        -h|--help) usage; exit 0 ;;
        *) die "Unknown argument: $1" "Run with --help for usage." ;;
    esac
done

[[ "$(uname -s)" == "Darwin" ]] || die "This script needs macOS."
for tool in cargo swift xcrun lipo vtool strip otool install_name_tool codesign plutil ditto python3; do
    command -v "$tool" >/dev/null 2>&1 || die "$tool is missing." "Install Xcode and Rust."
done
for icon in "${ICONS[@]}"; do
    [[ -f "$icon" ]] || die "${icon#"$REPO_ROOT/"} is missing." "Create it with assets/icon/generate.sh."
done

[[ -n "$VERSION" ]] || VERSION="$(tr -d '[:space:]' < "$REPO_ROOT/VERSION")"
[[ "$VERSION" =~ ^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$ ]] \
    || die "\"$VERSION\" is not a version." "Expected three numbers separated by dots, such as 1.2.3."
BUILD_NUMBER="${BUILD_NUMBER:-$VERSION}"
[[ "$BUILD_NUMBER" =~ ^[0-9]+(\.[0-9]+){0,2}$ ]] \
    || die "\"$BUILD_NUMBER\" is not a build number." "Expected up to three numbers separated by dots."

IDENTITY="${SCREENSHOT_SIGN_IDENTITY:--}"
TIMESTAMP="--timestamp"
[[ "$IDENTITY" != "-" ]] || TIMESTAMP="--timestamp=none"

MIN_MACOS="$(plutil -extract LSMinimumSystemVersion raw "$TEMPLATES/App/Info.plist")"
SDK_VERSION="$(xcrun --sdk macosx --show-sdk-version)" \
    || die "The macOS SDK is missing." "Select an Xcode with xcode-select."

mkdir -p "$OUTPUT_DIR"
OUTPUT_DIR="$(cd -- "$OUTPUT_DIR" && pwd -P)"
APP="$OUTPUT_DIR/Screenshot.app"
CONTENTS="$APP/Contents"
STUDIO="$CONTENTS/Helpers/Screenshot Studio.app"
UPDATER="$CONTENTS/Helpers/screenshot-updater"
ASSISTANTS_HELPER="$CONTENTS/Helpers/$ASSISTANTS"
ENCODER="$CONTENTS/XPCServices/Encoder.xpc"
READER="$CONTENTS/XPCServices/Reader.xpc"
RECORDER="$CONTENTS/XPCServices/Recorder.xpc"
EXTENSION="$CONTENTS/PlugIns/Controls.appex"
ZIP="$OUTPUT_DIR/$ZIP_NAME"

step "Screenshot $VERSION (build $BUILD_NUMBER) for ${ARCHS[*]}"

step "Building the core"
"$SCRIPT_DIR/build-core.sh" ${CORE_FLAGS[@]+"${CORE_FLAGS[@]}"}

step "Building the programs"
SWIFT_FLAGS=(-c release --package-path "$MACOS_DIR" --scratch-path "$SCRATCH_PATH")
# What takes time happens in the core and in the system, so the programs around them can be small.
SWIFT_FLAGS+=(-Xswiftc -Osize)
for arch in "${ARCHS[@]}"; do SWIFT_FLAGS+=(--arch "$arch"); done
for product in "${PRODUCTS[@]}" "$CONTROLS"; do
    swift build "${SWIFT_FLAGS[@]}" --product "$product" || die "$product did not build."
done
BIN_DIR="$(swift build "${SWIFT_FLAGS[@]}" --show-bin-path)"

step "Linking what they share only once"
rm -rf "$LINK_DIR"
LINK_FLAGS=(--package "$MACOS_DIR" --scratch "$SCRATCH_PATH" --products "$BIN_DIR" --core "$CORE_DIR/lib" --output "$LINK_DIR" --minimum "$MIN_MACOS")
for arch in "${ARCHS[@]}"; do LINK_FLAGS+=(--arch "$arch"); done
"$SCRIPT_DIR/link-app.py" "${LINK_FLAGS[@]}" "${PRODUCTS[@]}" "$CONTROLS" || die "The programs could not be linked."

# Where a program finds the libraries of the app. The updater takes them along when it leaves the app to replace it.
libraries_of() {
    case "$1" in
        Screenshot) echo "@executable_path/../Frameworks" ;;
        ScreenshotUpdater) echo "@executable_path/../Frameworks" "@executable_path" ;;
        # The first one finds the core the way the program does that has loaded it, and the other one needs none.
        "$KIT_LIBRARY" | "$CONTROLS") ;;
        *) echo "@executable_path/../../../../Frameworks" ;;
    esac
}

# Copies a program or a library to the stage, stripped, after checking what it is made for and what it links.
prepare() {
    local product="$1" source="$LINK_DIR/$1" target="$STAGE_DIR/$1" arch found stamp linked strangers log path
    [[ -f "$source" ]] || die "$product is not in $LINK_DIR."

    cp "$source" "$target"
    log="$(strip -S -x "$target" 2>&1)" || die "strip failed for $product." "$log"
    # The programs look for libraries in the app and nowhere else.
    while read -r path; do
        log="$(install_name_tool -delete_rpath "$path" "$target" 2>&1)" || die "$product keeps the path $path." "$log"
    done < <(otool -arch "${ARCHS[0]}" -l "$target" | awk '$1 == "cmd" { command = $2 } command == "LC_RPATH" && $1 == "path" { print $2 }')
    for path in $(libraries_of "$product"); do
        log="$(install_name_tool -add_rpath "$path" "$target" 2>&1)" || die "$product finds no libraries." "$log"
    done
    chmod 755 "$target"

    found=" $(lipo -archs "$target") "
    for arch in "${ARCHS[@]}"; do
        [[ "$found" == *" $arch "* ]] || die "$product lacks $arch; it has$found"
        found="${found/ $arch / }"
        stamp="$(vtool -arch "$arch" -show-build "$target" | awk '$1 == "minos" { print $2 }')"
        [[ "$stamp" == "$MIN_MACOS" ]] || die "$product is for macOS ${stamp:-?}, not $MIN_MACOS ($arch)."
        # macOS gives today's design only to programs with the stamp of a recent SDK.
        stamp="$(vtool -arch "$arch" -show-build "$target" | awk '$1 == "sdk" { print $2 }')"
        [[ "${stamp%.0}" == "${SDK_VERSION%.0}" ]] || die "$product has SDK ${stamp:-?}, not $SDK_VERSION ($arch)."
    done
    [[ -z "${found// /}" ]] || die "$product has more than ${ARCHS[*]}:$found"

    linked="$(otool -arch all -L "$target")"
    strangers="$(awk -v core="@rpath/$CORE_LIBRARY" -v kit="@rpath/$KIT_LIBRARY" \
        '/^\t/ && $1 !~ /^\/(System\/Library|usr\/lib)\// && $1 != core && $1 != kit { print $1 }' <<< "$linked" | sort -u)"
    [[ -z "$strangers" ]] || die "$product links something that is neither part of the app nor of the system:" "$strangers"
    # Whatever loads SwiftUI once keeps its memory for good, so only those may that never stay.
    [[ "$product" == ScreenshotStudio || "$product" == "$CONTROLS" || "$linked" != *SwiftUI* ]] || die "$product links SwiftUI."
    info "$product: ${ARCHS[*]}, macOS $MIN_MACOS, SDK $SDK_VERSION, $(($(stat -f %z "$target") / 1000)) KB"
}

step "Checking and stripping"
rm -rf "$STAGE_DIR"
mkdir -p "$STAGE_DIR"
for product in "${PRODUCTS[@]}" "$KIT_LIBRARY" "$CONTROLS"; do prepare "$product"; done
strip -S -x -o "$STAGE_DIR/$CORE_LIBRARY" "$CORE_DIR/lib/$CORE_LIBRARY" 2>/dev/null || die "strip failed for the core."
info "$CORE_LIBRARY: $(lipo -archs "$STAGE_DIR/$CORE_LIBRARY"), $(($(stat -f %z "$STAGE_DIR/$CORE_LIBRARY") / 1000)) KB"
strip -S -x -o "$STAGE_DIR/$ASSISTANTS" "$CORE_DIR/bin/$ASSISTANTS" 2>/dev/null || die "strip failed for $ASSISTANTS."
strangers="$(otool -arch all -L "$STAGE_DIR/$ASSISTANTS" | awk '/^\t/ && $1 !~ /^\/(System\/Library|usr\/lib)\// { print $1 }')"
[[ -z "$strangers" ]] || die "$ASSISTANTS links something that is not part of the system:" "$strangers"
info "$ASSISTANTS: $(lipo -archs "$STAGE_DIR/$ASSISTANTS"), $(($(stat -f %z "$STAGE_DIR/$ASSISTANTS") / 1000)) KB"

# Fills in a template and leaves no gap.
write_plist() {
    sed -e "s/__VERSION__/$VERSION/g" -e "s/__BUILD__/$BUILD_NUMBER/g" "$1" > "$2"
    if grep -q '__[A-Z]*__' "$2"; then die "${2#"$APP/"} still has placeholders."; fi
    plutil -lint -s "$2" || die "${2#"$APP/"} is not valid."
}

step "Assembling Screenshot.app"
rm -rf "$APP" "$ZIP"
mkdir -p "$CONTENTS/MacOS" "$CONTENTS/Frameworks" "$CONTENTS/Resources" "$STUDIO/Contents/MacOS" "$STUDIO/Contents/Resources" \
    "$ENCODER/Contents/MacOS" "$READER/Contents/MacOS" "$RECORDER/Contents/MacOS" "$EXTENSION/Contents/MacOS" "$EXTENSION/Contents/Resources"
write_plist "$TEMPLATES/App/Info.plist" "$CONTENTS/Info.plist"
write_plist "$TEMPLATES/Studio/Info.plist" "$STUDIO/Contents/Info.plist"
write_plist "$TEMPLATES/Encoder/Info.plist" "$ENCODER/Contents/Info.plist"
write_plist "$TEMPLATES/Reader/Info.plist" "$READER/Contents/Info.plist"
write_plist "$TEMPLATES/Recorder/Info.plist" "$RECORDER/Contents/Info.plist"
write_plist "$TEMPLATES/Controls/Info.plist" "$EXTENSION/Contents/Info.plist"
printf 'APPL????' > "$CONTENTS/PkgInfo"
printf 'APPL????' > "$STUDIO/Contents/PkgInfo"
install -m 644 "${ICONS[@]}" "$CONTENTS/Resources/"
# Studio takes the other one from the app that it is in.
install -m 644 "$REPO_ROOT/assets/icon/Screenshot.icns" "$STUDIO/Contents/Resources/"
cp "$STAGE_DIR/$CORE_LIBRARY" "$STAGE_DIR/$KIT_LIBRARY" "$CONTENTS/Frameworks/"
cp "$STAGE_DIR/Screenshot" "$CONTENTS/MacOS/Screenshot"
cp "$STAGE_DIR/ScreenshotStudio" "$STUDIO/Contents/MacOS/ScreenshotStudio"
cp "$STAGE_DIR/ScreenshotUpdater" "$UPDATER"
install -m 755 "$STAGE_DIR/$ASSISTANTS" "$ASSISTANTS_HELPER"
cp "$STAGE_DIR/Encoder" "$ENCODER/Contents/MacOS/Encoder"
cp "$STAGE_DIR/Reader" "$READER/Contents/MacOS/Reader"
cp "$STAGE_DIR/Recorder" "$RECORDER/Contents/MacOS/Recorder"
cp "$STAGE_DIR/$CONTROLS" "$EXTENSION/Contents/MacOS/$CONTROLS"
python3 "$SCRIPT_DIR/sync-strings.py" --output "$CONTENTS/Resources" --controls "$EXTENSION/Contents/Resources" --allow-missing
"$SCRIPT_DIR/extract-actions.sh" "$EXTENSION/Contents/Resources" "$MIN_MACOS" || die "Shortcuts would not find the app."
log="$(python3 "$SCRIPT_DIR/licenses.py" --output "$CONTENTS/Resources/Acknowledgements.txt" 2>&1)" || die "The licenses are not in order." "$log"
info "$log"
rm -rf "$STAGE_DIR"

# The hardened runtime accepts libraries of the same developer only. Without a certificate there is none, so it would
# not even accept the app's own.
RUNTIME=(--options runtime)
[[ "$IDENTITY" != "-" ]] || RUNTIME=()

# Signs one program or bundle; more options may follow its path.
sign() {
    local path="$1" name="${1#"$OUTPUT_DIR/"}" log attempt
    shift
    for attempt in 1 2 3; do
        # codesign wants --sign first and may ignore --options otherwise, without a word.
        if log="$(codesign --sign "$IDENTITY" --force ${RUNTIME[@]+"${RUNTIME[@]}"} "$TIMESTAMP" "$@" "$path" 2>&1)"; then
            log="$(codesign --display --verbose "$path" 2>&1)"
            [[ "$IDENTITY" == "-" || "$log" =~ flags=0x[0-9a-f]+\([a-z,-]*runtime ]] || die "$name has no hardened runtime."
            return
        fi
        # Apple's timestamp server does not always answer.
        [[ "$log" == *timestamp* ]] || break
        sleep $((attempt * 3))
    done
    # Whose certificate it is belongs in no log.
    [[ "$IDENTITY" == "-" ]] || log="$(sed -E 's/[A-Za-z ]+: [^:]*\([A-Z0-9]{10}\)/<certificate>/g' \
        <<< "${log//"$IDENTITY"/<certificate>}")"
    die "codesign could not sign $name." "$log"
}

if [[ "$IDENTITY" == "-" ]]; then
    step "Signing ad hoc"
else
    step "Signing with the certificate that SCREENSHOT_SIGN_IDENTITY names"
fi
xattr -cr "$APP"
# From the inside out, because each signature seals what is inside.
sign "$CONTENTS/Frameworks/$CORE_LIBRARY" --identifier io.github.zoefix.screenshot.core
sign "$CONTENTS/Frameworks/$KIT_LIBRARY" --identifier io.github.zoefix.screenshot.kit
sign "$UPDATER" --identifier io.github.zoefix.screenshot.updater
sign "$ASSISTANTS_HELPER" --identifier io.github.zoefix.screenshot.assistants
sign "$ENCODER" --entitlements "$TEMPLATES/Encoder/Encoder.entitlements"
sign "$READER" --entitlements "$TEMPLATES/Reader/Reader.entitlements"
sign "$RECORDER" --entitlements "$TEMPLATES/Recorder/Recorder.entitlements"
sign "$EXTENSION" --entitlements "$TEMPLATES/Controls/Controls.entitlements"
sign "$STUDIO"
# The permission for the microphone belongs to the app, although the service is what listens.
sign "$APP" --entitlements "$TEMPLATES/App/App.entitlements"
codesign --verify --deep --strict "$APP" || die "The signature is not valid."

SIZE="$(find "$APP" -type f -exec stat -f %z {} + | awk '{ total += $1 } END { print total + 0 }')"
((SIZE <= SIZE_LIMIT)) || die "Screenshot.app has $SIZE bytes, more than the $SIZE_LIMIT it may have."

if ((MAKE_ZIP)); then
    step "Packing $ZIP_NAME"
    "$SCRIPT_DIR/pack-app.sh" "$APP" "$ZIP"
fi

step "Done"
info "$APP ($((SIZE / 1000)) KB)"
if ((MAKE_ZIP)); then info "$ZIP ($(($(stat -f %z "$ZIP") / 1000)) KB)"; fi
