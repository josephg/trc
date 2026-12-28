#!/bin/bash
# show.sh CASE..: what the lab wrote, what became of it, and what the program does
cd "$(dirname "$0")"; O=$(mktemp -d)
$DERUST --edition 2024 --crate-type lib --crate-name lab --out-dir $O cases/lab.rs 2>/dev/null
for c in "$@"; do echo "=== $c"; SLICE_DUMP=1 VERIFY=1 SLICE=$c.rs $DERUST -j1 $OPT --edition 2024 --extern lab=$O/liblab.rlib $c.rs -o $O/x 2>&1; $O/x; echo "exit $?"; done
