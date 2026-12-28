#!/bin/bash
# What it costs to note what is read: the questions of all bodies, once, on one thread, with `main` as it was before
# (BEFORE, a folder with core/ of another commit), without notes and with them, by turns. Instructions and time are those
# of the whole run without the reading of the files.
#   core/traits/edits/price.sh BEFORE [ROUNDS]
set -euo pipefail
here=$(cd "$(dirname "$0")/../.." && pwd)
before=$1 rounds=${2:-7}
data=${DATA:-/scratch/derust/traits/ext}
for core in "$before" "$here"; do
    (cd "$core" && CARGO_TARGET_DIR="$core/target" cargo build --release -q -p derust-traits-world)
done
declare -A run=(
    [before]="$before/target/release/derust-traits-world"
    [off]="$here/target/release/derust-traits-world"
    [on]="$here/target/release/derust-traits-world"
)
for set in out more-out third-out; do
    for name in before off on; do
        flag=$([ $name = on ] && echo --reads || true)
        count() { perf stat -x, -e instructions:u "${run[$name]}" once "$data/$set" $flag "$@" 2>&1 >/dev/null | grep instructions | cut -d, -f1; }
        echo "$set $name instructions $(($(count) - $(count --just read)))"
    done
    for ((i = 0; i < rounds; i++)); do
        for name in before off on; do
            flag=$([ $name = on ] && echo --reads || true)
            "${run[$name]}" once "$data/$set" $flag 2>/dev/null | sed "s/^/$set $name $i: /"
        done
    done
done
