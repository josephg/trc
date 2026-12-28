#!/bin/sh
# On leaf: std_check.sh BINARY [FOLDER]: what this build of the reader says of the bodies of core, alloc and std, against rustc, by cause.
cd "$(dirname "$0")" || exit 1
O=${2:-/scratch/derust/core-body/std}; mkdir -p "$O/said"
for c in core alloc std; do "$1" "$O/out" $c@0.0.0 check --show 100000 --tree > "$O/said/$c" 2>&1 & done; wait
head -1 "$O"/out/core@*.counts "$O"/out/alloc@*.counts "$O"/out/std@*.counts
python3 causes.py "$O"/said/core "$O"/said/alloc "$O"/said/std
