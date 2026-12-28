#!/bin/bash
# All checks of the trial, rustc as the judge, each with a least number of bodies that have to come from core/body. Fails if a program is
# wrong for a reason that has no name, or if too few bodies went the new way.
cd "$(dirname "$0")/.."; bad=0
check() { echo "== $*"; "${@}" > "$TMPDIR/out"; local r=$?; grep -E "^(RESULT|fns that|   known|   old|   [0-9]+ |      )|^\[\(" "$TMPDIR/out" | cut -c1-700; [ $r = 0 ] || { bad=$((bad + 1)); echo "FAILED: $*"; }; }
export TMPDIR=${TMPDIR:-/tmp}
check env STEP=1 LEAST=220 python3 trial/cases.py "due/*.rs"
check env LEAST=9880 python3 trial/cases.py
check env LEAST=15 python3 trial/std/run.py
check env LEAST=6900 python3 trial/fuzz.py drop 150
check env LEAST=3400 python3 trial/fuzz.py box 64
check env LEAST=3100 python3 trial/fuzz.py temp 100
check env LEAST=2700 python3 trial/fuzz.py unwind 60
echo "ALL: $bad of 7 failed"; exit $bad
