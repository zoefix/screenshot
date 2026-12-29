#!/usr/bin/env bash
# Selects the newest released Xcode on a GitHub runner and installs the version of Rust in RUSTUP_TOOLCHAIN.
set -euo pipefail

list_released() {
    local xcode
    for xcode in /Applications/Xcode*.app; do
        # A pre-release has its plain name only as a link.
        if [[ -L "$xcode" || "$xcode" =~ [Bb]eta|[Cc]andidate|_[Rr][Cc] ]]; then continue; fi
        printf '%s %s\n' "$(plutil -extract CFBundleShortVersionString raw "$xcode/Contents/version.plist")" "$xcode"
    done
}

newest="$(list_released | sort -V | tail -1)"
[[ -n "$newest" ]] || { echo "::error::There is no released Xcode on this runner."; exit 1; }
sudo xcode-select --switch "${newest#* }"
xcodebuild -version
build="$(xcodebuild -version | awk 'END { print $NF }')"

rustup toolchain install "$RUSTUP_TOOLCHAIN" --profile minimal --no-self-update \
    --component clippy,rustfmt --target aarch64-apple-darwin,x86_64-apple-darwin

echo "tools=$(uname -m)-xcode-$build-rust-$RUSTUP_TOOLCHAIN" >> "$GITHUB_OUTPUT"
