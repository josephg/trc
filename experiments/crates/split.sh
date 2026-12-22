#!/bin/bash
# split.sh DERUST TEST.rs.. : each program once as a whole and once as a library image with `fn main() { lib::main() }` on top. Same output?
D=$1; shift; o=$(mktemp -d); ok=0; bad=0; none=0
lim() { perl -e 'alarm 10; exec @ARGV' "$@"; }
for f in "$@"; do
  sed -E 's/^fn main\(\)/pub fn main()/' "$f" > $o/thelib.rs; echo 'fn main() { thelib::main(); }' > $o/user.rs
  lim $D $f -o $o/a >/dev/null 2>&1 || continue
  if ! lim $D $o/thelib.rs -o $o/i --lib > $o/e 2>&1; then none=$((none+1)); why="$why$(head -1 $o/e | cut -c1-90)\n"; continue; fi
  lim $o/a > $o/a.out 2>/dev/null; ra=$?
  r=; for j in 1 8; do lim $D $o/user.rs -o $o/b$j --dep $o/i -j $j > $o/e 2>&1 || { r="$(head -1 $o/e | cut -c1-150)"; [ -n "$r" ] || r=crash; break; }; lim $o/b$j > $o/b.out 2>/dev/null; rb=$?; [ $ra = $rb ] && cmp -s $o/a.out $o/b.out || r="output differs ($ra $rb)"; done
  [ -n "$r" ] || cmp -s $o/b1 $o/b8 || r="-j changes the output"
  if [ -z "$r" ]; then ok=$((ok+1)); else bad=$((bad+1)); echo "BAD $f: $r"; fi
done
echo "$ok same, $bad not, $none not possible as an image:"; printf "$why" | sort | uniq -c; rm -rf $o
