#!/usr/bin/env bash
# Generate and replay only the compiled CLI's built-in structural fixtures.
set -euo pipefail

if (( $# < 3 )); then
    printf 'Usage: bash %s <mergewitness-binary> <absolute-git-bin-dir> <absolute-git-bin-dir> [...]\n' "$0" >&2
    exit 1
fi

cli=$1
shift
if [[ ! -f $cli || ! -x $cli ]]; then
    printf 'Not an executable CLI file: %s\n' "$cli" >&2
    exit 1
fi
# A bare filename must refer to the given local file, not a PATH lookup.
if [[ $cli != */* ]]; then
    cli=./$cli
fi

dirs=("$@")
versions=()
for dir in "${dirs[@]}"; do
    if [[ $dir != /* || $dir == *:* || ! -x $dir/git ]]; then
        printf 'Expected an absolute directory with an executable git: %s\n' "$dir" >&2
        exit 1
    fi
    versions+=("$("$dir/git" --version)")
done

scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT
cases=(same-line delete-modify rename-rename add-add rename-delete)
count=0

for i in "${!dirs[@]}"; do
    for fixture in "${cases[@]}"; do
        witness="$scratch/$i-$fixture.json"
        if ! PATH="${dirs[i]}:$PATH" "$cli" demo-conflict --case "$fixture" --witness "$witness" >/dev/null; then
            printf 'Witness generation failed: %s | %s\n' "$fixture" "${versions[i]}" >&2
            exit 1
        fi
        for j in "${!dirs[@]}"; do
            if (( i == j )); then
                continue
            fi
            if ! PATH="${dirs[j]}:$PATH" "$cli" replay-conflict "$witness" >/dev/null; then
                printf 'Replay failed: %s | %s -> %s\n' "$fixture" "${versions[i]}" "${versions[j]}" >&2
                exit 1
            fi
            count=$((count + 1))
        done
    done
done
printf 'Reproduced %d cross-installation replays (%s).\n' "$count" "${versions[*]}"
