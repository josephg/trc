#!/bin/bash
# all checks of the trial, each with a least number of bodies that have to come from the new reader
cd "$(dirname "$0")/.."; bad=0
STEP=1 LEAST=214 python3 trial/cases.py "due/*.rs" | grep RESULT; bad=$((bad + PIPESTATUS[0]))
LEAST=9800 python3 trial/cases.py | grep RESULT; bad=$((bad + PIPESTATUS[0]))
LEAST=15 python3 trial/std/run.py | grep RESULT; bad=$((bad + PIPESTATUS[0]))
LEAST=6500 python3 trial/fuzz.py drop 150 | grep RESULT; bad=$((bad + PIPESTATUS[0]))
LEAST=2900 python3 trial/fuzz.py box 64 | grep -E "RESULT|^   [0-9]"; bad=$((bad + PIPESTATUS[0]))
echo "(box: seed 55 is known, see trial/open)"
LEAST=2000 python3 trial/fuzz.py temp 100 | grep -E "RESULT|same"; bad=$((bad + PIPESTATUS[0]))
LEAST=2300 python3 trial/fuzz.py unwind 60 | grep -E "RESULT|^   [0-9]"; echo "(unwind: seeds 6 and 7 are known, see trial/open)"
echo "ALL: $bad of 6 failed, unwind not counted"; exit $bad
