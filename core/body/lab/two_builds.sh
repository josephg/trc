#!/bin/sh
# two_builds.sh OLD NEW: which bodies two builds kept by `judge.py --keep NAME` read or judge differently, on the same data:
#   q test --data bodies,reader-OLD,reader-NEW -- core/body/lab/two_builds.sh OLD NEW
D=${DATA:?it needs q test --data bodies,reader-..}/bodies; W=$(mktemp -d); trap 'rm -r "$W"' EXIT
for f in "$D"/crates/out/*+own.bodies "$D"/std/out/*+own.bodies; do
    c=$(basename "$f" +own.bodies); o=$(dirname "$f")
    for b in "$1" "$2"; do
        { "$DATA/reader-$b/$b" "$o" "$c" code; "$DATA/reader-$b/$b" "$o" "$c" check --show 1000000; } > "$W/$b" 2>&1
        grep ' right (' "$W/$b" | sed "s/^/$b: /"
    done
    diff "$W/$1" "$W/$2" | grep '^[<>]' || true
done
