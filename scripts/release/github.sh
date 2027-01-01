# shellcheck shell=bash
# The release on GitHub. Every call is made as the owner of the repository, whatever account gh is set to.

REPO="zoefix/screenshot"
OWNER="${REPO%%/*}"
owner_token=""

github() {
    # Without a token gh would fall back to the active account.
    [[ -n "$owner_token" ]] || return 1
    GH_TOKEN="$owner_token" GH_HOST=github.com GH_PROMPT_DISABLED=1 GH_NO_UPDATE_NOTIFIER=1 gh "$@"
}

# Takes the token from GH_TOKEN, or else the owner's from gh. Fails unless it belongs to the owner.
use_owner_account() {
    local login
    owner_token="${GH_TOKEN:-}"
    # Nothing that the build starts needs it.
    unset GH_TOKEN GITHUB_TOKEN
    if [[ -z "$owner_token" ]]; then
        owner_token="$(gh auth token --hostname github.com --user "$OWNER" 2>/dev/null)" || return 1
    fi
    login="$(github api user --jq .login 2>/dev/null)" || login=""
    if [[ "$login" != "$OWNER" ]]; then
        owner_token=""
        return 1
    fi
}

# The commit that main is at on GitHub.
main_commit() { github api "repos/$REPO/git/ref/heads/main" --jq .object.sha; }

# The last CI run for a commit on main: its number, its status and its conclusion. Prints nothing when there is none.
ci_run() {
    github api "repos/$REPO/actions/workflows/ci.yml/runs?head_sha=$1&event=push&per_page=1" \
        --jq '.workflow_runs[0] // empty | "\(.id) \(.status) \(.conclusion)"'
}

# How that run went: "passed", "running", "failed" with the names of the jobs, or "no run".
# It is "untested" when nothing has failed, but GitHub had no machine for the job with the given name.
ci_result() {
    local commit="$1" optional="$2" run status jobs failed
    run="$(ci_run "$commit")" || return 1
    if [[ -z "$run" ]]; then echo "no run"; return; fi
    read -r run status _ <<< "$run"
    if [[ "$status" != "completed" ]]; then echo "running"; return; fi
    # A job that depends on another one is skipped, which says nothing about it.
    jobs="$(github api "repos/$REPO/actions/runs/$run/jobs?per_page=100" --jq \
        '.jobs[] | select(.conclusion != "success" and .conclusion != "skipped") | .name + (if (.runner_name // "") == "" then " (no machine)" else "" end)')" || return 1
    failed="$(grep -Fxv "$optional (no machine)" <<< "$jobs" | paste -sd ',' - | sed 's/,/, /g')" || true
    if [[ -z "$jobs" ]]; then
        echo "passed"
    elif [[ -z "$failed" ]]; then
        echo "untested"
    else
        echo "failed: $failed"
    fi
}

# The commit of a tag. Prints nothing when there is no such tag.
tag_commit() {
    github api "repos/$REPO/git/matching-refs/tags/$1" --jq ".[] | select(.ref == \"refs/tags/$1\") | .object.sha"
}

# All releases, one per line, such as "v1.2.3 published" or "v1.2.4 draft".
list_releases() {
    github api --paginate "repos/$REPO/releases?per_page=100" \
        --jq '.[] | .tag_name + (if .draft then " draft" else " published" end)'
}

# Creates the tag, unless an earlier attempt did.
ensure_tag() {
    local tag="$1" commit="$2" existing
    existing="$(tag_commit "$tag")" || return 1
    if [[ -n "$existing" ]]; then
        [[ "$existing" == "$commit" ]]
        return
    fi
    github api --method POST "repos/$REPO/git/refs" -f "ref=refs/tags/$tag" -f "sha=$commit" --silent
}

# Puts the notes and all files of a folder into a draft, either a new one or what an earlier attempt left.
fill_draft() {
    local tag="$1" title="$2" notes="$3" folder="$4" action="create" releases
    releases="$(list_releases)" || return 1
    if grep -Fxq "$tag draft" <<< "$releases"; then action="edit"; fi
    github release "$action" "$tag" --repo "$REPO" --draft --verify-tag --title "$title" --notes-file "$notes" \
        >/dev/null || return 1
    github release upload "$tag" --repo "$REPO" --clobber "$folder"/*
}

# Fetches the files back and compares them, because nothing can be taken back once people have it.
draft_matches() {
    local tag="$1" folder="$2" copy="$2.check" status=1
    rm -rf "$copy"
    mkdir -p "$copy" || return 1
    if github release download "$tag" --repo "$REPO" --dir "$copy" && diff -r "$folder" "$copy" >/dev/null; then
        status=0
    fi
    rm -rf "$copy"
    return "$status"
}

publish_draft() { github release edit "$1" --repo "$REPO" --draft=false --latest >/dev/null; }

# Whether people without an account get this file from the latest release, as the app and the installer do.
is_public() {
    local file="$1" found
    for _ in 1 2 3 4 5 6; do
        found="$(curl --silent --fail --location --proto '=https' --max-time 30 \
            "https://github.com/$REPO/releases/latest/download/$(basename "$file")")" || found=""
        if [[ "$found" == "$(<"$file")" ]]; then return; fi
        sleep 5
    done
    return 1
}
