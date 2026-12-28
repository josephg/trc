#!/bin/bash
# trial: old reader and slice side by side
cd "$(dirname "$0")"; O=$(mktemp -d)
rustc +1.101.0 --edition 2024 -A warnings p.rs -o $O/r 2>&1 | tail -3
for w in "" "-O"; do
  $DERUST $w --edition 2024 p.rs -o $O/old 2>&1 | grep -v ^warning | head -5
  SLICE_OLD=1 SLICE=$PWD/a.rs $DERUST $w -j1 --edition 2024 p.rs -o $O/x 2>&1 | grep "SLICE old" | cut -d" " -f3- | sort > $O/s1; VERIFY=1 SLICE=$PWD/a.rs $DERUST $w -j1 --edition 2024 p.rs -o $O/new > $O/log 2>&1; echo "== exit $? options [$w]"; grep -v "^ \|^$" $O/log | grep -v "^warning" | cut -c1-600 | head -${LINES_:-60}
  grep "SLICE took" $O/log | cut -d" " -f3- | sort -u > $O/s2; LC_ALL=C join <(LC_ALL=C sort $O/s1) <(LC_ALL=C sort $O/s2) 2>/dev/null | head -40; for a in 0 1 2 4; do $O/r $a > $O/a 2> $O/ae; ra=$?; $O/new $a > $O/b 2> $O/be; rb=$?; cmp $O/a $O/b && echo "arg $a same output, exits $ra $rb"; done
  for i in 1 2 3; do $O/old 3 2>&1 | grep TIME | sed 's/^/old /'; $O/new 3 2>&1 | grep TIME | sed 's/^/new /'; done
done
