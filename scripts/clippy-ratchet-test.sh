#!/usr/bin/env bash
# Tests scripts/clippy-ratchet.sh against fixtures of clippy's JSON output, so
# its pass, raise and lower verdicts are checked without running clippy.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# One clippy warning message as cargo prints it.
warning() {
    local lint=$1 file=$2 line=$3
    printf '{"reason":"compiler-message","message":{"level":"warning","code":{"code":"clippy::%s"},"spans":[{"is_primary":true,"file_name":"%s","line_start":%s,"column_start":5}]}}\n' \
        "$lint" "$file" "$line"
}

# Baseline: 2 unwrap_used, 1 pedantic.
printf '{"unwrap_used": 2, "pedantic": 1}\n' > "$work/baseline.json"

{
    warning unwrap_used src/a.rs 1
    warning unwrap_used src/b.rs 2
    warning needless_pass_by_value src/c.rs 3
    # The same warning again, as --all-targets reports shared code twice.
    warning unwrap_used src/a.rs 1
    printf '{"reason":"compiler-artifact"}\n'
} > "$work/at.json"

cp "$work/at.json" "$work/extra.json"
warning unwrap_used src/d.rs 4 >> "$work/extra.json"

head -n 2 "$work/at.json" | tail -n 1 > "$work/fewer.json"
warning needless_pass_by_value src/c.rs 3 >> "$work/fewer.json"

cp "$work/at.json" "$work/pedantic.json"
warning doc_markdown src/e.rs 5 >> "$work/pedantic.json"

run() {
    CLIPPY_BASELINE="$work/baseline.json" CLIPPY_JSON="$1" "$root/scripts/clippy-ratchet.sh" 2>&1
}

failures=0
expect() {
    local name=$1 fixture=$2 want_status=$3 want_text=$4 output status
    set +e
    output=$(run "$fixture")
    status=$?
    set -e
    # A substring match, not grep -q: its exit status in a pipe is a race.
    if [ "$status" -ne "$want_status" ] || [[ "$output" != *"$want_text"* ]]; then
        echo "FAIL: $name (status $status, wanted $want_status; wanted text: $want_text)"
        printf '%s\n' "$output" | sed 's/^/    /'
        failures=$((failures + 1))
    else
        echo "ok: $name"
    fi
}

expect "counts at the baseline pass (a duplicate is counted once)" "$work/at.json" 0 "every count is at its baseline"
expect "one more warning fails and is listed" "$work/extra.json" 1 "unwrap_used has 3 warning(s), above the baseline of 2"
expect "the new warning's location is shown" "$work/extra.json" 1 "src/d.rs:4:5"
expect "one fewer asks to lower the baseline" "$work/fewer.json" 1 "lower the baseline to 1"
expect "a new lint counts under pedantic" "$work/pedantic.json" 1 "pedantic has 2 warning(s), above the baseline of 1"

if [ "$failures" -ne 0 ]; then
    echo "$failures ratchet test(s) failed."
    exit 1
fi
echo "All ratchet tests passed."
