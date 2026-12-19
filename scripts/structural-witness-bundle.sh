#!/usr/bin/env bash
# Produce or validate only the five built-in structural fixture witnesses.
set -euo pipefail

if [[ $# != 3 ]]; then
    printf 'Usage: bash %s <generate|replay> <mergewitness-binary> <bundle-dir>\n' "$0" >&2
    exit 1
fi

mode=$1
cli=$2
bundle=$3
if [[ ! -f $cli || ! -x $cli || ! -d $bundle ]]; then
    printf 'Expected a compiled executable and an existing bundle directory\n' >&2
    exit 1
fi
if [[ $cli != */* ]]; then
    cli=./$cli
fi

case "$mode" in
    generate|replay) ;;
    *) printf 'Unknown bundle operation: %s\n' "$mode" >&2; exit 1 ;;
esac

cases=(same-line delete-modify rename-rename add-add rename-delete)
for fixture in "${cases[@]}"; do
    witness="$bundle/$fixture.json"
    if [[ $mode == generate ]]; then
        "$cli" demo-conflict --case "$fixture" --witness "$witness" >/dev/null
    else
        # Only fixed filenames are accepted. The CLI bounds and validates the
        # JSON, then constructs its own fixture instead of running artifact data.
        if [[ ! -f $witness || -L $witness ]]; then
            printf 'Missing or invalid fixture file: %s\n' "$witness" >&2
            exit 1
        fi
        "$cli" replay-conflict "$witness"
    fi
done
