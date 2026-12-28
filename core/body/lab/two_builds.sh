#!/bin/sh
# On leaf: two_builds.sh OLD NEW: which bodies two builds kept by `judge.py --keep NAME` read or judge differently, on the same data.
B=/scratch/derust/core-body/bin; D=/scratch/derust/core-body/data-2; W=$(mktemp -d); trap 'rm -r "$W"' EXIT
for f in "$D"/crates/out/*+own.bodies "$D"/std/out/*+own.bodies; do
    c=$(basename "$f" +own.bodies); o=$(dirname "$f")
    for b in "$1" "$2"; do
        { "$B/$b" "$o" "$c" code; "$B/$b" "$o" "$c" check --show 1000000; } > "$W/$b" 2>&1
        grep ' right (' "$W/$b" | sed "s/^/$b: /"
    done
    diff "$W/$1" "$W/$2" | grep '^[<>]' || true
done
