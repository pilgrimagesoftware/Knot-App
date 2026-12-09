#!/usr/bin/env bash
# The clippy ratchet: selected warnings may only go down.
#
# Runs clippy over the workspace with each ratcheted lint and `clippy::pedantic`
# turned on as warnings, counts the warnings per lint (every lint not in
# RATCHET_LINTS is counted under "pedantic"), and compares the counts with the
# baseline for this platform, ci/clippy-baseline.<platform>.json:
#
#   - a count above its baseline fails, listing that lint's warnings: fix the
#     new one, or - only with a reason given in the pull request - raise the
#     baseline;
#   - a count below its baseline also fails, asking for the baseline to be
#     lowered to the new count, so a fix is locked in and the baseline only
#     ever moves down.
#
# Lints with no warnings at all are not counted here: they are denied
# outright in the workspace's [workspace.lints.clippy] table.
#
# A warning is counted once per lint and location, though --all-targets checks
# shared code more than once.
#
# Usage:
#   scripts/clippy-ratchet.sh              check against the baseline
#   scripts/clippy-ratchet.sh --measure    print the counts as baseline JSON
#
# Environment:
#   CLIPPY_BASELINE  the baseline file (default: this platform's)
#   CLIPPY_JSON      read clippy's JSON messages from this file instead of
#                    running cargo (used by scripts/clippy-ratchet-test.sh)
#   CLIPPY_RATCHET_REQUIRE_BASELINE
#                    set (CI does) to fail when this platform has no baseline
set -euo pipefail

# The lints counted by name. Everything else clippy reports is counted under
# "pedantic", which is the only other group turned on.
RATCHET_LINTS=(
    unwrap_used
    expect_used
    await_holding_lock
    await_holding_refcell_ref
    let_underscore_must_use
    let_underscore_future
    dbg_macro
    todo
    unimplemented
    print_stderr
    print_stdout
)

platform() {
    case "$(uname -s)" in
        Darwin) echo macos ;;
        Linux) echo linux ;;
        *) echo other ;;
    esac
}

root=$(cd "$(dirname "$0")/.." && pwd)
baseline=${CLIPPY_BASELINE:-$root/ci/clippy-baseline.$(platform).json}

# Clippy's JSON messages: from CLIPPY_JSON, or a fresh run.
messages() {
    if [ -n "${CLIPPY_JSON:-}" ]; then
        cat "$CLIPPY_JSON"
        return
    fi
    local flags=(-W clippy::pedantic)
    for lint in "${RATCHET_LINTS[@]}"; do
        flags+=(-W "clippy::$lint")
    done
    (cd "$root" && cargo clippy --locked --quiet --workspace --all-targets \
        --message-format=json -- "${flags[@]}")
}

# One line per distinct warning: "<lint>\t<file>:<line>:<column>".
warnings() {
    jq -r 'select(.reason == "compiler-message")
           | .message
           | select(.level == "warning")
           | select(.code.code? // "" | startswith("clippy::"))
           | (.spans | map(select(.is_primary)) | first // .spans[0]) as $span
           | "\(.code.code | ltrimstr("clippy::"))\t\($span.file_name):\($span.line_start):\($span.column_start)"' \
        | sort -u
}

# The counts as JSON, from warnings() on stdin: each ratcheted lint by name,
# the rest under "pedantic".
counts() {
    local named
    named=$(printf '%s\n' "${RATCHET_LINTS[@]}" | jq -R . | jq -s .)
    jq -R -s --argjson named "$named" '
        split("\n") | map(select(length > 0) | split("\t")[0])
        | reduce .[] as $lint ({};
            (if ($named | index($lint)) then $lint else "pedantic" end) as $key
            | .[$key] += 1)'
}

found=$(messages | warnings)
measured=$(printf '%s\n' "$found" | counts)

if [ "${1:-}" = "--measure" ]; then
    printf '%s\n' "$measured" | jq -S .
    exit 0
fi

if [ ! -f "$baseline" ]; then
    echo "clippy ratchet: no baseline for this platform ($baseline). Measured:"
    printf '%s\n' "$measured" | jq -S .
    # CI requires one; a developer on another platform is not held to it.
    if [ -n "${CLIPPY_RATCHET_REQUIRE_BASELINE:-}" ]; then
        exit 1
    fi
    exit 0
fi

failed=0
keys=$( { jq -r 'keys[]' "$baseline"; printf '%s\n' "$measured" | jq -r 'keys[]'; } | sort -u)
while read -r key; do
    [ -n "$key" ] || continue
    base=$(jq -r --arg key "$key" '.[$key] // 0' "$baseline")
    now=$(printf '%s\n' "$measured" | jq -r --arg key "$key" '.[$key] // 0')
    if [ "$now" -gt "$base" ]; then
        failed=1
        echo "clippy ratchet: $key has $now warning(s), above the baseline of $base."
        echo "  Fix the new one(s). Raising the baseline needs a reason in the pull request."
        if [ "$key" = pedantic ]; then
            # Every warning not counted by name.
            listed=$(printf '%s\n' "$found" | jq -R -r --argjson named "$(printf '%s\n' "${RATCHET_LINTS[@]}" | jq -R . | jq -s .)" \
                'select(length > 0) | (split("\t")[0]) as $lint | select(($named | index($lint)) | not)')
        else
            listed=$(printf '%s\n' "$found" | jq -R -r --arg key "$key" 'select(split("\t")[0] == $key)')
        fi
        printf '%s\n' "$listed" | head -50 | sed 's/^/    /'
    elif [ "$now" -lt "$base" ]; then
        failed=1
        echo "clippy ratchet: $key is down to $now from $base - lower the baseline to $now in $(basename "$baseline")."
    fi
done <<< "$keys"

if [ "$failed" -ne 0 ]; then
    exit 1
fi
echo "clippy ratchet: every count is at its baseline."
