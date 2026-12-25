#!/bin/bash
# tests/core.sh <compiler> files.. : programs that need what core has, against rustc.
. "$(dirname "$0")/../tools/rustversion.sh"
export RUSTC_BOOTSTRAP=1 # some of the tests need a feature
D=$1; shift; S=${TMPDIR:-/tmp}/derust-core-$RUSTUP_TOOLCHAIN; mkdir -p $S; export D S; ulimit -t 20
one() { f=$1; b=$S/$(basename $f .rs)
  [ $b.want -nt $f ] || { RUSTC_BOOTSTRAP=1 rustc --edition 2021 -A warnings -C overflow-checks=on $f -o $b.rc 2>$b.rerr || { echo "ORACLE-REJECTS $f"; exit; }; $b.rc > $b.want 2>/dev/null; r=$?; [ $r = 134 ] && r=101; echo "exit $r" >> $b.want; }
  $D $f -o $b.dr 2> $b.err || { echo "COMPILE-FAIL $f: $(head -2 $b.err | tr '\n' ' ')"; exit; }
  $b.dr > $b.got 2>/dev/null; echo "exit $?" >> $b.got
  cmp -s $b.want $b.got && echo "ok $f" || { echo "FAIL $f"; diff $b.want $b.got | head -8; }; }
export -f one
printf '%s\n' "$@" | xargs -P 3 -I{} bash -c 'one {}' 2>/dev/null | sort
