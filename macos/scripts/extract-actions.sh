#!/usr/bin/env bash
# Writes down what Shortcuts, Spotlight and Siri can do with the app, which they read without starting anything. Xcode
# does this for its own projects, SwiftPM does not.
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"
MACOS_DIR="$(cd -- "$SCRIPT_DIR/.." && pwd -P)"
SOURCES="$MACOS_DIR/Sources/Controls"
TEXTS="$MACOS_DIR/Resources/Controls/Texts.json"
WORK="$MACOS_DIR/.build/actions"
MODULE="Controls"

if [[ $# -ne 2 ]]; then
    echo "Usage: $(basename "$0") <folder for Metadata.appintents> <oldest macOS>" >&2
    exit 64
fi
OUTPUT="$1"
TARGET="arm64-apple-macos$2"

rm -rf "$WORK" "$OUTPUT/Metadata.appintents"
mkdir -p "$WORK" "$OUTPUT"

# The compiler notes the values that it knows of everything that conforms to one of these.
cat > "$WORK/protocols.json" <<'JSON'
["AnyResolverProviding", "AppEntity", "AppEnum", "AppIntent", "AppIntentsPackage", "AppShortcutProviding", "AppShortcutsProvider", "DynamicOptionsProvider", "EntityQuery", "TransientEntity"]
JSON
find "$SOURCES" -name '*.swift' | sort > "$WORK/sources.txt"
FILES=()
while IFS= read -r file; do FILES+=("$file"); done < "$WORK/sources.txt"
xcrun swiftc -parse-as-library -swift-version 6 -module-name "$MODULE" -target "$TARGET" -wmo -emit-object -o "$WORK/$MODULE.o" \
    -emit-const-values-path "$WORK/$MODULE.swiftconstvalues" \
    -Xfrontend -const-gather-protocols-file -Xfrontend "$WORK/protocols.json" "${FILES[@]}"
echo "$WORK/$MODULE.swiftconstvalues" > "$WORK/values.txt"

TOOLCHAIN="$(dirname "$(dirname "$(dirname "$(xcrun --find swiftc)")")")"
if ! log="$(xcrun appintentsmetadataprocessor --output "$OUTPUT" --toolchain-dir "$TOOLCHAIN" --module-name "$MODULE" \
    --sdk-root "$(xcrun --sdk macosx --show-sdk-path)" --xcode-version "$(xcodebuild -version | awk '/^Build version/ { print $3 }')" \
    --platform-family macOS --deployment-target "$2" --target-triple "$TARGET" \
    --source-file-list "$WORK/sources.txt" --swift-const-vals-list "$WORK/values.txt" --force 2>&1)"; then
    printf '%s\n' "$log" >&2
    exit 1
fi

# A text that is not in the table would stay in English, and nobody would notice.
python3 - "$OUTPUT/Metadata.appintents/extract.actionsdata" "$TEXTS" "$SOURCES" <<'PYTHON'
import json
import re
import sys
from pathlib import Path

metadata = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
texts = set(json.loads(Path(sys.argv[2]).read_text(encoding="utf-8")))
declared = set(re.findall(r"struct (\w+): AppIntent\b", "".join(file.read_text(encoding="utf-8") for file in Path(sys.argv[3]).glob("*.swift"))))


def keys(value):
    if isinstance(value, dict):
        yield from (value[name] for name in ("key", "formatString") if isinstance(value.get(name), str))
        for part in value.values():
            yield from keys(part)
    elif isinstance(value, list):
        for part in value:
            yield from keys(part)


problems = [f"{name} was not found." for name in sorted(declared - set(metadata["actions"]))]
problems += [f"There is no translation of “{key}”." for key in sorted(set(keys(metadata)) - texts) if key]
if problems:
    sys.exit("\n".join(problems))
print(f"{len(metadata['actions'])} actions for Shortcuts")
PYTHON
