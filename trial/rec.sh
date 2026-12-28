#!/bin/bash
# fn rec: the code of both readers with -O, and the times by turns
cd "$(dirname "$0")"; O=$(mktemp -d)
cat > $O/rec.rs <<'E'
fn rec(n: u64) -> u64 { if n < 2 { n } else { rec(n - 1) + rec(n - 2) } }
fn main() { let k: u64 = std::env::args().nth(1).map_or(40, |x| x.parse().unwrap()); let t = std::time::Instant::now(); let r = rec(k); eprintln!("TIME {}", t.elapsed().as_micros()); println!("{r}"); }
E
grep -v '^fn main' $O/rec.rs > $O/lab.rs
SLICE_OLD=1 SLICE_DUMP=1 SLICE=$O/lab.rs $DERUST -O -g -j1 --edition 2024 $O/rec.rs -o $O/old 2>&1 | grep -B40 "old rec" | grep -v extra
SLICE_DUMP=1 SLICE=$O/lab.rs $DERUST -O -g -j1 --edition 2024 $O/rec.rs -o $O/new 2>&1 | grep -B60 "took rec" | grep -v extra
for w in old new; do echo "--- $w"; objdump -d --no-show-raw-insn $O/$w | awk '/^[0-9a-f]+ <rec::rec>:/{p=1} /^$/{p=0} p' | head -70; done
for i in 1 2 3 4 5 6 7; do for w in old new; do echo "$w $($O/$w 40 2>&1 >/dev/null)"; done; done | sort | awk '{a[$1]=a[$1]" "$3} END{for(k in a) print k, a[k]}'
for w in old new; do perf stat -e instructions:u,cycles:u,branch-misses:u $O/$w 38 2>&1 | grep ":u"; done
