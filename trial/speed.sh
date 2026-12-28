#!/bin/bash
# programs of both readers: instructions, cycles, times by turns; and where fn rec lies in p.rs
cd "$(dirname "$0")"; O=$(mktemp -d)
grep -v '^fn main' speed/iters.rs > $O/iters.lab
for w in "" "-O"; do
  SLICE_OLD=1 SLICE=a.rs $DERUST $w -g -j1 --edition 2024 p.rs -o $O/p.old 2>/dev/null; SLICE=a.rs $DERUST $w -g -j1 --edition 2024 p.rs -o $O/p.new 2>&1 | grep -c "SLICE took"
  SLICE_OLD=1 SLICE=$O/iters.lab $DERUST $w -g -j1 --edition 2024 speed/iters.rs -o $O/i.old 2>/dev/null; SLICE=$O/iters.lab $DERUST $w -g -j1 --edition 2024 speed/iters.rs -o $O/i.new 2>&1 | grep "SLICE" | cut -d" " -f2 | sort | uniq -c
  rustc +1.101.0 $w --edition 2024 -A warnings speed/iters.rs -o $O/i.r; echo "rustc $($O/i.r 3) old $($O/i.old 3) new $($O/i.new 3)"
  for x in old new; do objdump -d --no-show-raw-insn $O/p.$x | awk '/^[0-9a-f]+ <p::rec>:/{p=1;print} /^$/{p=0} p' > $O/rec.$x; head -1 $O/rec.$x; done
  cmp <(sed 's/^ *[0-9a-f]*:\t//; s/[0-9a-f]* <p::rec/ <p::rec/' $O/rec.old | tail -n +2) <(sed 's/^ *[0-9a-f]*:\t//; s/[0-9a-f]* <p::rec/ <p::rec/' $O/rec.new | tail -n +2) && echo "rec: the same instructions"
  for p in "p 3" "i 40"; do set -- $p; for x in old new; do echo "[$w] $1.$x $(perf stat -x, -e instructions:u $O/$1.$x $2 2>&1 >/dev/null | grep instr | cut -d, -f1) instructions, size $(size $O/$1.$x | tail -1 | cut -f1), ms:" $(for i in 1 2 3 4 5 6 7; do :; done); done; done
  for i in 1 2 3 4 5 6 7 8 9; do for x in old new; do s=$(date +%s%N); $O/i.$x 40 >/dev/null; e=$(date +%s%N); echo "iters.$x $(( (e-s)/100000 ))"; $O/p.$x 3 2>&1 >/dev/null | awk -v x=$x '/TIME/{print "collatz."x, $3*10; print "rec."x, $5*10; print "matrix."x, $7*10}'; done; done | sort -k1,1 -k2,2n | awk '{a[$1]=a[$1]" "$2} END{for(k in a) print "[tenths of ms]", k, a[k]}' | sort
done
