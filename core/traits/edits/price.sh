#!/bin/bash
# What a clean build pays: the questions of all bodies, once, on one thread, by several builds of the solver by turns.
#   core/traits/edits/price.sh ROUNDS NAME=CORE[,FLAG..] ..
# CORE: a folder core/ of some commit, or . for this one. FLAG: for `derust-traits-world once`, such as --reads.
# Instructions are those of the run without the reading of the files.
set -euo pipefail
here=$(cd "$(dirname "$0")/../.." && pwd)
rounds=$1
shift
data=${DATA:?it needs q bench --data traits}/traits
declare -A program flags
names=()
for one in "$@"; do
    name=${one%%=*} rest=${one#*=}
    core=${rest%%,*}
    [ "$core" = . ] && core=$here
    (cd "$core" && CARGO_TARGET_DIR="$core/target" cargo build --release -q -p derust-traits-world)
    names+=("$name")
    program[$name]=$core/target/release/derust-traits-world
    flags[$name]=$(echo "${rest#"${rest%%,*}"}" | tr , ' ')
done
count() { perf stat -x, -e instructions:u "$@" 2>&1 >/dev/null | grep instructions | cut -d, -f1; }
for set in out more-out third-out; do
    for name in "${names[@]}"; do
        run=("${program[$name]}" once "$data/$set" ${flags[$name]})
        echo "$set $name instructions $(($(count "${run[@]}") - $(count "${run[@]}" --just read)))"
    done
    for ((i = 0; i < rounds; i++)); do
        for name in "${names[@]}"; do
            "${program[$name]}" once "$data/$set" ${flags[$name]} 2>/dev/null | sed "s/^/$set $name $i: /"
        done
    done
done
