#!/usr/bin/env bash
# Fails when a workflow uses a third-party action or reusable workflow by a
# movable ref (a tag or a branch) instead of a full commit SHA.
#
# A tag or branch can be repointed by whoever controls that repository, and
# the release workflows run with write access to this repository and the
# Homebrew tap, so every `uses:` outside this repository is pinned to the
# 40-hex commit it was reviewed at, with the version in a trailing comment
# for Dependabot and for readers:
#
#   uses: actions/checkout@<40-hex sha> # v7.0.1
#
# Local actions and workflows (`./...`) are part of this repository and are
# exempt. Pass directories to check other locations; the default is the
# workflow and composite-action directories.
set -euo pipefail

dirs=("$@")
if [ "${#dirs[@]}" -eq 0 ]; then
    dirs=(.github/workflows .github/actions)
fi

files=()
for dir in "${dirs[@]}"; do
    [ -d "$dir" ] || continue
    while IFS= read -r file; do
        files+=("$file")
    done < <(find "$dir" -type f \( -name '*.yml' -o -name '*.yaml' \) | sort)
done

pinned='^[^@[:space:]]+@[0-9a-f]{40}$'
uses_line='^[[:space:]]*(-[[:space:]]+)?uses:[[:space:]]*(.*)$'
failures=0
checked=0

for file in "${files[@]}"; do
    line_no=0
    while IFS= read -r line || [ -n "$line" ]; do
        line_no=$((line_no + 1))
        [[ $line =~ $uses_line ]] || continue
        ref=${BASH_REMATCH[2]}
        ref=${ref%%#*}          # drop the trailing version comment
        ref=${ref//[\"\']/}     # drop quotes
        ref=${ref%"${ref##*[![:space:]]}"}
        case "$ref" in
            ./*) continue ;;
        esac
        checked=$((checked + 1))
        if ! [[ $ref =~ $pinned ]]; then
            echo "::error file=$file,line=$line_no::'$ref' is not pinned to a full commit SHA"
            failures=$((failures + 1))
        fi
    done < "$file"
done

if [ "$failures" -gt 0 ]; then
    echo "$failures of $checked third-party uses: are not pinned to a commit SHA." >&2
    exit 1
fi
echo "All $checked third-party uses: are pinned to a commit SHA."
