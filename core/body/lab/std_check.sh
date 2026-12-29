#!/bin/sh
# std_check.sh BINARY: the bodies of core, alloc and std against rustc, by cause. BINARY is a build of the reader, as
# `judge.py --keep NAME` leaves it in kept/NAME: q test --data bodies -- ..
cd "$(dirname "$0")" || exit 1
B=${1:?which build}; O=${DATA:?it needs q test --data bodies}/bodies/std; S=$(mktemp -d); trap 'rm -r "$S"' EXIT
for c in core alloc std; do "$B" "$O/out" $c@0.0.0 check --show 100000 --tree > "$S/$c" 2>&1 & done; wait
head -1 "$O"/out/core@*.counts "$O"/out/alloc@*.counts "$O"/out/std@*.counts
python3 causes.py "$S"/core "$S"/alloc "$S"/std
