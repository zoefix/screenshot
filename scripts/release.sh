#!/usr/bin/env bash
# Releases a version of Screenshot from the maintainer's Mac, the only place that has the certificate to sign it.
set -euo pipefail

REPO_ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)"
MACOS_SCRIPTS="$REPO_ROOT/macos/scripts"
ZIP_NAME="Screenshot-macOS.zip"
SUMS_NAME="SHA256SUMS.txt"

# shellcheck source=scripts/release/apple.sh
source "$REPO_ROOT/scripts/release/apple.sh"
# shellcheck source=scripts/release/github.sh
source "$REPO_ROOT/scripts/release/github.sh"
# shellcheck source=scripts/release/windows.sh
source "$REPO_ROOT/scripts/release/windows.sh"

usage() {
    cat <<USAGE
Usage: scripts/release.sh <version> [--dry-run | --resume]

Checks that everything is ready, builds and signs Screenshot for macOS, has Apple
notarize it, signs the installers for Windows that CI has built, and publishes
all of it on GitHub. Nothing is public before the last step.

Options:
  --dry-run    Check, build, sign and pack the app for macOS, but do not notarize
               or publish. Goes on when a check fails, so that all of it can be
               tried.
  --resume     Continue a release that stopped after it was built, for example
               because Apple needed too long.
  -h, --help   Show this help.

Environment:
  SCREENSHOT_SIGN_IDENTITY    Name or SHA-1 of the Developer ID Application
                              certificate in the keychain.
  SCREENSHOT_NOTARY_PROFILE   Keychain profile for Apple's notary service, made
                              with "xcrun notarytool store-credentials".
  GH_TOKEN                    GitHub token of $OWNER (default: the one gh has).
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
# Stops without losing what has been done.
pause() {
    die "$1" "${@:2}" "Nothing has been published. Continue with: scripts/release.sh $VERSION --resume"
}

# What stands in the way of a release. The checks go on, so that one run shows all of it.
PROBLEMS=0
problem() {
    printf '    %sproblem:%s %s\n' "$RED" "$ERESET" "$1" >&2
    if [[ $# -gt 1 ]]; then printf '             %s\n' "${@:2}" >&2; fi
    PROBLEMS=$((PROBLEMS + 1))
}

VERSION=""
DRY_RUN=0
RESUME=0
while [[ $# -gt 0 ]]; do
    case "$1" in
        --dry-run) DRY_RUN=1 ;;
        --resume) RESUME=1 ;;
        -h|--help) usage; exit 0 ;;
        -*) die "Unknown option: $1" "Run with --help for usage." ;;
        *)
            [[ -z "$VERSION" ]] || die "More than one version was given." "Run with --help for usage."
            VERSION="${1#v}" ;;
    esac
    shift
done
[[ -n "$VERSION" ]] || { usage >&2; exit 64; }
[[ "$VERSION" =~ ^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$ ]] \
    || die "\"$VERSION\" is not a version." "Expected three numbers separated by dots, such as 1.2.3."
((DRY_RUN + RESUME < 2)) || die "--dry-run and --resume do not go together."

[[ "$(uname -s)" == "Darwin" ]] || die "This script needs macOS."
for tool in git gh python3 xcrun codesign security spctl plutil shasum curl cargo osslsigncode; do
    command -v "$tool" >/dev/null 2>&1 || die "$tool is missing."
done

TAG="v$VERSION"
NOTES="docs/releases/$TAG.md"
WORK="$REPO_ROOT/dist/release/$TAG"
((DRY_RUN == 0)) || WORK="$WORK-dry-run"
APP="$WORK/Screenshot.app"
# Exactly what goes to GitHub.
FILES="$WORK/files"
COMMIT=""
CERTIFICATE=""
# GitHub has few machines with the newest macOS, and often none is free. Then its tests run here.
NEWEST_JOB="macOS 27"
TEST_HERE=0

is_clean() { [[ -z "$(git -C "$REPO_ROOT" status --porcelain)" ]]; }

check_sources() {
    local branch
    COMMIT="$(git -C "$REPO_ROOT" rev-parse HEAD)"
    branch="$(git -C "$REPO_ROOT" symbolic-ref --quiet --short HEAD)" || branch="no branch"
    [[ "$branch" == "main" ]] || problem "Releases come from main, not from $branch."
    is_clean || problem "There are changes that are not committed."
    [[ "$(tr -d '[:space:]' < "$REPO_ROOT/VERSION")" == "$VERSION" ]] \
        || problem "The VERSION file does not say $VERSION."
    [[ -s "$REPO_ROOT/$NOTES" ]] || problem "$NOTES is missing or empty."
    python3 "$MACOS_SCRIPTS/sync-strings.py" --check || problem "Some texts are missing or wrong."
}

check_saved() {
    if [[ ! -s "$WORK/commit" || ! -d "$APP" ]]; then
        die "There is no release of $VERSION to continue." "Start one with: scripts/release.sh $VERSION"
    fi
    COMMIT="$(<"$WORK/commit")"
}

check_github() {
    local releases newest existing result
    if ! use_owner_account; then
        problem "GitHub cannot be used as $OWNER." "Sign in with \"gh auth login\", or put a token into GH_TOKEN."
        return
    fi
    if ! releases="$(list_releases)" || ! existing="$(tag_commit "$TAG")" || ! result="$(ci_result "$COMMIT" "$NEWEST_JOB")"; then
        problem "GitHub did not answer all questions about $REPO."
        return
    fi
    newest="$(awk '$2 == "published" { print $1 }' <<< "$releases" | sort -V | tail -1)"
    if [[ "$newest" == "$TAG" ]]; then
        problem "$TAG is already published."
    elif [[ "$(printf '%s\n' "$newest" "$TAG" | sort -V | tail -1)" != "$TAG" ]]; then
        problem "$newest is already published, and $TAG is older."
    fi
    [[ -z "$existing" || "$existing" == "$COMMIT" ]] || problem "The tag $TAG already stands for another commit."
    case "$result" in
        passed) ;;
        untested)
            if [[ "macOS $(sw_vers -productVersion | cut -d. -f1)" == "$NEWEST_JOB" ]]; then
                TEST_HERE=1
                info "GitHub had no machine with $NEWEST_JOB. This Mac has it, so the tests run here."
            else
                problem "Nobody has tested ${COMMIT:0:12} on $NEWEST_JOB: GitHub had no machine, and this Mac has another version."
            fi ;;
        *) problem "CI has not passed for ${COMMIT:0:12} ($result)." "https://github.com/$REPO/actions" ;;
    esac
    if ((RESUME == 0)) && [[ "$(main_commit)" != "$COMMIT" ]]; then
        problem "This is not the commit that main is at on GitHub."
    fi
}

check_apple() {
    if ((RESUME == 0)); then
        CERTIFICATE="$(find_certificate "${SCREENSHOT_SIGN_IDENTITY:-}")" \
            || problem "SCREENSHOT_SIGN_IDENTITY does not name one of the team's Developer ID certificates." \
                "\"security find-identity -v -p codesigning\" shows them. If two have the same name, use the SHA-1."
    fi
    has_notary_profile \
        || problem "SCREENSHOT_NOTARY_PROFILE does not name a keychain profile that Apple accepts." \
            "Make one with \"xcrun notarytool store-credentials\"."
}

check_windows() {
    has_release_keys \
        || problem "The keys that installed apps for Windows trust are not in the keychain." \
            "\"sign-release restore <backup.dmg>\" brings them back. See spec/UPDATES.md, 13.6."
}

# What CI does on the machines of GitHub.
test_here() {
    local probe=(--package-path "$REPO_ROOT/macos" --scratch-path "$REPO_ROOT/macos/.build/probe" -c release)
    step "Testing on macOS $(sw_vers -productVersion)"
    (cd -- "$REPO_ROOT/core" && cargo test --locked --workspace --quiet) || die "The core does not pass its tests."
    "$MACOS_SCRIPTS/build-core.sh" --host-only || die "The core cannot be built."
    "$MACOS_SCRIPTS/test.sh" || die "The app does not pass its tests."
    swift build "${probe[@]}" --product ScreenshotProbe -Xswiftc -enable-testing || die "The memory cannot be checked."
    "$(swift build "${probe[@]}" --show-bin-path)/ScreenshotProbe" memory 200 || die "The app keeps too much memory."
    "$MACOS_SCRIPTS/build-app.sh" --host-only --no-zip --output "$WORK/test" || die "The app cannot be built."
    "$MACOS_SCRIPTS/test-update.py" --updater "$WORK/test/Screenshot.app/Contents/Helpers/screenshot-updater" \
        || die "Updating does not work."
    rm -rf "$WORK/test"
}

build() {
    rm -rf "$WORK"
    mkdir -p "$WORK"
    SCREENSHOT_SIGN_IDENTITY="$CERTIFICATE" "$MACOS_SCRIPTS/build-app.sh" \
        --version "$VERSION" --output "$WORK" --no-zip
    if ((DRY_RUN)); then return; fi

    is_signed_by_team "$APP" || die "The app is not signed the way updates and the installer demand."
    if ! is_clean || [[ "$(git -C "$REPO_ROOT" rev-parse HEAD)" != "$COMMIT" ]]; then
        die "The sources changed during the build." "Start over once they are committed and pushed."
    fi
    cp "$REPO_ROOT/$NOTES" "$WORK/notes.md"
    printf '%s\n' "$COMMIT" > "$WORK/commit"
}

notarize() {
    local submission result
    if [[ ! -s "$WORK/submission" ]]; then
        step "Sending the app to Apple"
        "$MACOS_SCRIPTS/pack-app.sh" "$APP" "$WORK/upload.zip"
        submission="$(submit "$WORK/upload.zip")" || pause "Apple did not take the app."
        printf '%s\n' "$submission" > "$WORK/submission"
        rm -f "$WORK/upload.zip"
    fi
    submission="$(<"$WORK/submission")"

    step "Waiting for Apple"
    info "Submission $submission. This takes minutes, rarely hours, and stops by itself after $PATIENCE."
    info "It can be interrupted and continued with: scripts/release.sh $VERSION --resume"
    result="$(wait_for_apple "$submission")" || result="no answer"
    case "$result" in
        Accepted) ;;
        "In Progress"|"no answer") pause "Apple has not approved the app yet ($result)." ;;
        *)
            show_objections "$submission"
            # There is nothing to continue: the app has to change.
            rm -f "$WORK/submission" "$WORK/commit"
            die "Apple did not approve the app ($result)." "Fix what it lists above and start over." ;;
    esac

    step "Attaching Apple's ticket"
    staple "$APP" || pause "The ticket could not be attached."
    is_signed_by_team "$APP" || die "The signature of $APP is not valid."
    has_ticket "$APP" || die "$APP has no valid ticket."
    is_accepted_by_gatekeeper "$APP" || die "macOS would not let people open $APP."
}

# A release that goes on later has them already.
fetch_windows() {
    if [[ -d "$WORK/windows" ]]; then return; fi
    step "Fetching the installers for Windows"
    fetch_installers "$COMMIT" "$WORK/windows" \
        || pause "GitHub has no installers from ${COMMIT:0:12} that it vouches for."
}

pack() {
    step "Packing $ZIP_NAME"
    rm -rf "$FILES"
    mkdir -p "$FILES"
    "$MACOS_SCRIPTS/pack-app.sh" "$APP" "$FILES/$ZIP_NAME"
    info "$FILES/$ZIP_NAME ($(($(stat -f %z "$FILES/$ZIP_NAME") / 1000)) KB)"
}

sign_windows() {
    step "Signing the installers for Windows, and the checksums of all files"
    info "macOS may ask whether the keys can be used."
    cp "$WORK/windows/"*.exe "$FILES"
    sign_release sign "$FILES" || pause "The files for Windows were not signed."
}

publish() {
    step "Uploading to a draft of $TAG"
    ensure_tag "$TAG" "$COMMIT" || pause "GitHub has no tag $TAG for ${COMMIT:0:12}."
    fill_draft "$TAG" "Screenshot $VERSION" "$WORK/notes.md" "$FILES" || pause "The upload failed."
    draft_matches "$TAG" "$FILES" || pause "The files on GitHub are not the ones that were uploaded."

    step "Publishing $TAG"
    publish_draft "$TAG" || pause "GitHub did not publish the draft."
    is_public "$FILES/$SUMS_NAME" \
        || die "$TAG is published, but people cannot download it yet." "https://github.com/$REPO/releases/latest"
}

if ((DRY_RUN + RESUME == 0)) && [[ -s "$WORK/submission" ]]; then
    die "Apple already has a build of $VERSION." "Continue with: scripts/release.sh $VERSION --resume" \
        "Or delete $WORK to start over."
fi

step "Checking"
if ((RESUME)); then check_saved; else check_sources; fi
check_github
check_apple
check_windows
if ((PROBLEMS == 0)); then
    info "$TAG can be released from ${COMMIT:0:12}."
elif ((DRY_RUN)); then
    info "A real release would stop here."
else
    die "$TAG stays unreleased because of the problems above."
fi

# Keeps the Mac awake for as long as this script runs.
caffeinate -i -w "$$" &

if ((TEST_HERE && RESUME == 0)); then test_here; fi
if ((RESUME == 0)); then build; fi
if ((DRY_RUN)); then
    pack
    step "Done"
    info "A real release would now have Apple notarize the app, sign the installers for Windows from CI,"
    info "tag ${COMMIT:0:12} as $TAG and publish everything."
    ((PROBLEMS == 0)) || die "Before that, $PROBLEMS of the checks above have to pass."
    exit 0
fi
fetch_windows
notarize
pack
sign_windows
publish

step "Done"
info "Screenshot $VERSION is out: https://github.com/$REPO/releases/tag/$TAG"
