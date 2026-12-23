#!/bin/bash
# tests/races.sh DERUST [N]: compiles programs whose threads ask for the same things at the same moment N times (200) with -j 8. Every time the same bytes.
# With `Konst.ty` taken back while it was read, 51 failed 67 times of 1,000 on 8 cores of leaf, 53 30 times; on the Mac never.
D=$1; N=${2:-200}; T=$(mktemp -d); trap 'rm -rf "$T"' EXIT; cd "$(dirname "$0")/.." || exit 1; ulimit -t 20
for f in tests/core/{51_fmt,53_byte_str}.rs; do
    "$D" "$f" -j 1 -o "$T/one" || exit 1; bad=0
    for ((i = 0; i < N; i++)); do "$D" "$f" -j 8 -o "$T/x" 2>"$T/e" && cmp -s "$T/one" "$T/x" || { bad=$((bad + 1)); head -3 "$T/e"; }; done
    [ $bad = 0 ] || { echo "BAD $f: $bad of $N with -j 8"; exit 1; }
done
echo "races: 2 programs $N times ok"
