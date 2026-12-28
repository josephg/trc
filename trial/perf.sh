#!/bin/bash
# where the lowering spends its instructions, over 40 programs
cd "$(dirname "$0")/cases"; O=$(mktemp -d); $DERUST --edition 2024 --crate-type lib --crate-name lab --out-dir $O lab.rs 2>/dev/null
for n in $(seq -w 100 139); do echo "SLICE=gen$n.rs $DERUST -j1 --edition 2024 --extern lab=$O/liblab.rlib gen$n.rs -o $O/x 2>/dev/null"; done > $O/all.sh
perf record -q -e instructions:u -F 20000 -g --call-graph fp -o $O/p bash $O/all.sh 2>&1 | tail -2
perf report -i $O/p --no-children --stdio -g none 2>/dev/null | grep -v "^#" | grep -E "slice|Names" | head -30
echo "--- with what they call"; perf report -i $O/p --children --stdio -g none 2>/dev/null | grep -E "slice|onepass|func1|finish|intern|parts|all_fields|HashMap|subst" | head -60
