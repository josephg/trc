#!/bin/sh
# On leaf: std_check.sh [BINARY [FOLDER]]: the bodies of core, alloc and std against rustc, by cause. BINARY is a build of the reader;
# if it is left out, the last one that judge.py has made.
cd "$(dirname "$0")" || exit 1
B=${1:-/scratch/derust/core-body/target/release/derust-body-lab}; O=${2:-/scratch/derust/core-body/std}; mkdir -p "$O/said"
for c in core alloc std; do "$B" "$O/out" $c@0.0.0 check --show 100000 --tree > "$O/said/$c" 2>&1 & done; wait
head -1 "$O"/out/core@*.counts "$O"/out/alloc@*.counts "$O"/out/std@*.counts
python3 causes.py "$O"/said/core "$O"/said/alloc "$O"/said/std
