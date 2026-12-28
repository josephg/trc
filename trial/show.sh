#!/bin/bash
# show.sh CASE..: what the new reader wrote, what became of it, and what the program does. CASE is a file, with or without .rs
cd "$(dirname "$0")"; O=$(mktemp -d); ulimit -f 500000
$DERUST $OPT --edition 2024 --crate-type lib --crate-name lab --out-dir $O cases/lab.rs 2>/dev/null
for c in "$@"; do c=${c%.rs}; echo "=== $c"; read -r W _ <<< "$(python3 world.py $c.rs | tail -1)"
SLICE_DUMP=1 VERIFY=1 SLICE=$W timeout 60 $DERUST -j1 $OPT --edition 2024 --extern lab=$O/liblab.rlib $c.rs -o $O/x 2>&1; (ulimit -v 2000000; timeout 20 $O/x); echo "exit $?"; done
