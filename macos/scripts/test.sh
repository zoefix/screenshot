#!/usr/bin/env bash
# Runs the tests, one after the other. If they get stuck, shows where and fails, instead of waiting until somebody gives up.
set -euo pipefail

if [[ "${1:-}" == -h || "${1:-}" == --help ]]; then
    cat <<USAGE
Usage: $(basename "$0") [options that swift build and swift test have in common]

Needs macos/scripts/build-core.sh to have run before.

Environment:
  TEST_LIMIT   Seconds until the tests count as stuck (default: 480).
USAGE
    exit 0
fi

MACOS_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)"
LIMIT="${TEST_LIMIT:-480}"

descendants() {
    local child
    for child in $(pgrep -P "$1"); do
        echo "$child"
        descendants "$child"
    done
}

# Prints the tests that have begun and not ended. With several bundles, each has a file of its own until the end.
unfinished() {
    local process files=()
    for process in $(descendants "$1"); do
        files+=("$(ps -ww -o command= -p "$process" | sed -n 's/.*--event-stream-output-path \([^ ]*\).*/\1/p')")
    done
    python3 - "$EVENTS" "${files[@]}" <<'PYTHON'
import json, os, sys

open_tests = {}
for file in dict.fromkeys(sys.argv[1:]):
    if not os.path.isfile(file):
        continue
    for line in open(file, encoding="utf-8"):
        try:
            event = json.loads(line)
            payload = event["payload"]
            if event["kind"] == "event" and payload["kind"] in ("testStarted", "testEnded", "testSkipped"):
                if payload["kind"] == "testStarted":
                    open_tests[payload["testID"]] = None
                else:
                    open_tests.pop(payload["testID"], None)
        except (KeyError, TypeError, ValueError):
            continue
print("\n".join(open_tests) or "No test has begun, or all have ended.")
PYTHON
}

# Prints what every thread of every process below the given one is waiting for, then ends all of them.
expose() {
    local process
    for process in $(descendants "$1"); do
        ps -o pid=,etime=,command= -p "$process" || continue
        sample "$process" 1 -mayDie -file /dev/stdout 2>/dev/null \
            | sed -n '/^Call graph/,/^Total number in stack/p' | head -500 || true
    done
    # The parent first, or it would start the next bundle of tests.
    kill -STOP "$1" 2>/dev/null || true
    for process in $(descendants "$1") "$1"; do kill -KILL "$process" 2>/dev/null || true; done
}

swift build --package-path "$MACOS_DIR" --build-tests "$@"
# Many of them wait for services of the system, and block a thread meanwhile. Side by side they would take all threads that
# there are, and then none is left for the answers.
EVENTS="$(mktemp)"
trap 'rm -f "$EVENTS"' EXIT
swift test --package-path "$MACOS_DIR" --skip-build --no-parallel --event-stream-output-path "$EVENTS" --event-stream-version 0 "$@" &
tests=$!

for ((waited = 0; waited < LIMIT; waited += 1)); do
    kill -0 "$tests" 2>/dev/null || break
    sleep 1
done
if kill -0 "$tests" 2>/dev/null; then
    echo "::error::The tests did not finish within $LIMIT seconds. This is where they are:"
    unfinished "$tests"
    expose "$tests"
    exit 1
fi
wait "$tests"
