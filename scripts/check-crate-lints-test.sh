#!/usr/bin/env bash
# Tests scripts/check-crate-lints.sh against fixture crate directories.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

crate() {
    local dir=$1 name=$2 body=$3
    mkdir -p "$dir/$name"
    printf '[package]\nname = "%s"\n\n%b' "$name" "$body" > "$dir/$name/Cargo.toml"
}

crate "$work/good" a '[dependencies]\nserde.workspace = true\n\n[lints]\nworkspace = true\n'
crate "$work/good" b '[lints] # inherited\nworkspace = true # every lint\n'
crate "$work/missing" a '[lints]\nworkspace = true\n'
crate "$work/missing" b '[dependencies]\nserde.workspace = true\n'
# `workspace = true` under another section does not count.
crate "$work/elsewhere" a '[dependencies.serde]\nworkspace = true\n\n[lints]\n'

failures=0
expect() {
    local name=$1 dir=$2 want_status=$3 want_text=$4 output status
    set +e
    output=$("$root/scripts/check-crate-lints.sh" "$dir" 2>&1)
    status=$?
    set -e
    if [ "$status" -ne "$want_status" ] || [[ "$output" != *"$want_text"* ]]; then
        echo "FAIL: $name (status $status, wanted $want_status; wanted text: $want_text)"
        printf '%s\n' "$output" | sed 's/^/    /'
        failures=$((failures + 1))
    else
        echo "ok: $name"
    fi
}

expect "every crate inheriting passes" "$work/good" 0 "All 2 crate(s) inherit"
expect "a crate without [lints] fails and is named" "$work/missing" 1 "missing/b/Cargo.toml: no [lints] section"
expect "workspace = true outside [lints] does not count" "$work/elsewhere" 1 "elsewhere/a/Cargo.toml"

if [ "$failures" -ne 0 ]; then
    echo "$failures crate-lints test(s) failed."
    exit 1
fi
echo "All crate-lints tests passed."
