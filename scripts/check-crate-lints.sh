#!/usr/bin/env bash
# Fails when a workspace crate does not inherit the workspace's lints.
#
# The denied lints and the ratchet's baseline assume every crate reads
# [workspace.lints]. A crate whose Cargo.toml has no `[lints]` section with
# `workspace = true` silently opts out: its denied lints are allowed again and
# its warnings move under the ratchet's counts unseen. Each crate must have
#
#   [lints]
#   workspace = true
#
# Usage: scripts/check-crate-lints.sh [crates-directory]   (default: crates)
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
crates=${1:-$root/crates}

# Whether `manifest` sets `workspace = true` inside its `[lints]` section.
inherits() {
    awk '
        /^[[:space:]]*\[/ { in_lints = ($0 ~ /^[[:space:]]*\[lints\][[:space:]]*(#.*)?$/) ; next }
        in_lints && /^[[:space:]]*workspace[[:space:]]*=[[:space:]]*true[[:space:]]*(#.*)?$/ { found = 1 }
        END { exit found ? 0 : 1 }
    ' "$1"
}

missing=0
checked=0
while IFS= read -r manifest; do
    checked=$((checked + 1))
    if ! inherits "$manifest"; then
        echo "$manifest: no [lints] section with workspace = true; add it so the crate inherits the workspace lints."
        missing=$((missing + 1))
    fi
done < <(find "$crates" -mindepth 2 -maxdepth 2 -name Cargo.toml | sort)

if [ "$missing" -gt 0 ]; then
    echo "$missing of $checked crate(s) do not inherit the workspace lints."
    exit 1
fi
echo "All $checked crate(s) inherit the workspace lints."
