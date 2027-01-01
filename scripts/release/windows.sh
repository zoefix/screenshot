# shellcheck shell=bash
# The installers for Windows. This Mac cannot build them, so CI does. But only this Mac has the keys to sign them.

INSTALLERS=(Screenshot-Windows-x64.exe Screenshot-Windows-arm64.exe)

sign_release() {
    cargo run --quiet --locked --release --manifest-path "$REPO_ROOT/windows/Cargo.toml" \
        --package screenshot-updater --features signing --bin sign-release -- "$@"
}

# Whether this Mac has the keys that installed apps trust. Does not look at them, which would need the maintainer.
has_release_keys() {
    local updater="$REPO_ROOT/windows/updater"
    [[ "$(<"$updater/release-key.txt")" =~ ^[0-9a-f]{64}$ && -s "$updater/release-certificate.pem" ]] \
        && security find-generic-password -s io.github.zoefix.screenshot.release-keys >/dev/null 2>&1
}

# Gets the installers that CI has built from a commit on main. GitHub vouches for where they come from, so nobody who
# has only got hold of the account can slip in others.
fetch_installers() {
    local commit="$1" folder="$2" parts="$2.parts" run name
    run="$(ci_run "$commit")" || return 1
    run="${run%% *}"
    [[ -n "$run" ]] || return 1
    rm -rf "$parts"
    for name in "${INSTALLERS[@]}"; do
        github run download "$run" --repo "$REPO" --name "${name%.exe}" --dir "$parts" || return 1
        github attestation verify "$parts/$name" --repo "$REPO" --source-digest "$commit" --source-ref refs/heads/main \
            --signer-workflow "$REPO/.github/workflows/ci.yml" --deny-self-hosted-runners >/dev/null || return 1
    done
    rm -rf "$folder"
    mv "$parts" "$folder"
}
