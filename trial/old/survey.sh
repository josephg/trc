#!/bin/bash
# Does today's reader keep the new rule of loops? All of tests/run*, with and without -O.
cd "$(dirname "$0")/../../tests"; O=$(mktemp -d)
one() { d=$(mktemp -d); for w in "" "-O"; do VERIFY=1 $DERUST $w --edition 2024 "$1" -o $d/x > $d/log 2>&1; r=$?; if grep -q "from outside" $d/log; then echo "BREAKS [$w] $1 $(grep -m1 -o 'internal:.*' $d/log | cut -c1-200)"; elif [ $r = 0 ]; then echo OK; else echo "NOT BUILT"; fi; done; rm -rf $d; }
export -f one
ls run*/*.rs | xargs -P ${CORES:-4} -I{} bash -c 'one {}' > $O/all
grep BREAKS $O/all | head -20; sort $O/all | grep -v BREAKS | uniq -c; echo "breaks: $(grep -c BREAKS $O/all)"
