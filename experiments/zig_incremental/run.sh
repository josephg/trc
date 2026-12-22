#!/bin/bash
# run.sh : on leaf, after copying this directory to ~/src/derust/target/zig/exp and unpacking official Zig builds (checksums from
# ziglang.org/download/index.json) in ~/src/derust/target/zig/{master,rel}, and Zig's source of the same commit in src/.
# The bench lock is taken per measurement. Results behind docs/research/zig-incremental.md.
set -e; cd ~/src/derust/target/zig; mkdir -p log g
for p in "90 1" "900 1" "900 9" "18000 1" "18000 180"; do set -- $p; python3 exp/gen.py $1 g/$1-$2 $2; done
L="flock ../bench.lock"
for d in 90-1 900-1 900-9; do $L python3 exp/cold.py g/$d -n 7; done          # LLVM makes this slow; -nollvm leaves it out
$L python3 exp/cold.py g/18000-180 -n 3 -nollvm
for d in 90-1 900-1 900-9 18000-180 18000-1; do $L python3 exp/inc.py master/zig g/$d ${d%-*} -n 7; done
$L python3 exp/inc.py master/zig g/900-9 900 -soak 25 -seed 1
$L python3 exp/inc.py master/zig g/900-9 900 -n 3 -x -fllvm -only body,type
$L python3 exp/restart.py master/zig g/900-9 -n 5
$L python3 exp/watch.py master/zig gen g/900-9 900 -n 7
$L python3 exp/watch.py master/zig zig src -n 7
