# shellcheck shell=bash
# The signature and Apple's approval. The names of the certificate and of the notary profile stay out of every message.

TEAM_ID="6ZFGXDJSXR"
BUNDLE_ID="io.github.zoefix.screenshot"
PATIENCE="2h"

# Prints the SHA-1 of the team's Developer ID certificate with the given name or SHA-1. Fails when there is none, or
# more than one.
find_certificate() {
    local wanted="$1" capitals listed line pattern found=""
    pattern='^ *[0-9]+\) ([0-9A-F]{40}) "(Developer ID Application: .* \('"$TEAM_ID"'\))"$'
    capitals="$(tr '[:lower:]' '[:upper:]' <<< "$wanted")"
    listed="$(security find-identity -v -p codesigning 2>/dev/null)" || return 1
    while IFS= read -r line; do
        [[ "$line" =~ $pattern ]] || continue
        [[ "$capitals" == "${BASH_REMATCH[1]}" || "$wanted" == "${BASH_REMATCH[2]}" ]] || continue
        [[ -z "$found" || "$found" == "${BASH_REMATCH[1]}" ]] || return 1
        found="${BASH_REMATCH[1]}"
    done <<< "$listed"
    [[ -n "$found" ]] && printf '%s\n' "$found"
}

notary() {
    local profile="${SCREENSHOT_NOTARY_PROFILE:-}" messages status=0
    [[ -n "$profile" ]] || return 1
    { messages="$(xcrun notarytool "$@" --keychain-profile "$profile" 2>&1 >&3 3>&-)" || status=$?; } 3>&1
    [[ -z "$messages" ]] || printf '%s\n' "${messages//"$profile"/<profile>}" >&2
    return "$status"
}

# Whether Apple accepts the credentials in the profile.
has_notary_profile() { notary history --output-format json >/dev/null 2>&1; }

# Sends an archive to Apple and prints the number of the submission.
submit() {
    local answer submission
    answer="$(notary submit "$1" --output-format json)" || return 1
    submission="$(plutil -extract id raw -o - - <<< "$answer")" || return 1
    [[ "$submission" =~ ^[0-9A-Fa-f-]{36}$ ]] && printf '%s\n' "$submission"
}

# Waits for Apple to decide and prints the result: Accepted, Invalid, Rejected, or In Progress when time is up.
wait_for_apple() {
    local answer
    # Fails when time is up and also when the connection breaks, so the result is asked for separately.
    notary wait "$1" --timeout "$PATIENCE" --output-format json >/dev/null || true
    answer="$(notary info "$1" --output-format json)" || return 1
    plutil -extract status raw -o - - <<< "$answer"
}

# Prints what Apple objects to.
show_objections() {
    local log
    log="$(notary log "$1")" || return 0
    python3 -c '
import json, sys
log = json.load(sys.stdin)
for issue in log.get("issues") or [{"message": log.get("statusSummary") or "no reason given"}]:
    print("   ", ": ".join(str(issue[key]) for key in ("path", "architecture", "message") if issue.get(key)))
' <<< "$log" >&2 || true
}

staple() {
    local attempt
    for attempt in 1 2 3 4 5 6; do
        if xcrun stapler staple -q "$1"; then return; fi
        # A new ticket takes a moment to reach all of Apple's servers.
        ((attempt == 6)) || sleep $((attempt * 10))
    done
    return 1
}

is_signed_by_team() {
    local requirement="identifier \"$BUNDLE_ID\" and anchor apple generic"
    requirement+=" and certificate 1[field.1.2.840.113635.100.6.2.6]"
    requirement+=" and certificate leaf[field.1.2.840.113635.100.6.1.13]"
    requirement+=" and certificate leaf[subject.OU] = \"$TEAM_ID\""
    codesign --verify --deep --strict -R "=$requirement" "$1" >/dev/null 2>&1
}

has_ticket() { xcrun stapler validate -q "$1" >/dev/null 2>&1; }

# Whether Gatekeeper would let people open it. What it prints can include the name on the certificate.
is_accepted_by_gatekeeper() {
    local verdict
    verdict="$(spctl --assess --type execute --verbose "$1" 2>&1)" || return 1
    [[ "$verdict" == *"source=Notarized Developer ID"* ]]
}
