#!/bin/bash
# tests/messages.sh COMPILER [TARGET RUNNER]: stdout, stderr and exit code of each case of tests/messages.rs are those with rustc, whose number of the thread and place
# within its library are left out, and so are real addresses. A case that rustc aborts needs no more than to be killed or to end with 134.
# FLAGS: more options of the compiler, such as `--image` of the real std.
export RUSTC_BOOTSTRAP=1 # some of the tests need a feature
. "$(dirname "$0")/../tools/rustversion.sh"
cd "$(dirname "$0")"; ulimit -t 20 -c 0; cc=$1 target=$2 run=$3; d=$(mktemp -d); trap 'rm -rf "$d"' EXIT; bad=0; export RUST_BACKTRACE=0
. ./oracle.sh; rustc --edition 2021 -A warnings $(checks $cc $FLAGS) --cfg oracle messages.rs -o $d/r || exit 1
# rustc's program is one of the host: there -1 has 64 bits.
export wrap=; case $target in wasm32*) wrap='; s/18446744073709551615/4294967295/';; esac
norm() { sed -E "s/but is 0x[0-9a-f]{5,}$/but is ADDRESS/; s/^thread 'main' \([0-9]+\)/thread 'main'/; s/panicked at (\/|<core>).*:\$/panicked at LIBRARY:/$wrap; /^[a-z]*: line [0-9]+: .*Abort trap|^[a-z]*: line [0-9]+: .*Aborted/d; /^Error: failed to run main module/,/^exit/{/^exit/!d;}"; }
# Without the checks these crash, or do whatever the machine does: they say nothing.
none=; case "$(checks $cc $FLAGS)" in *debug-assertions=off*) none=" 99 100 103 105 106 107 108 109 114 ";; esac
all=$(sed -n 's/^        \([0-9]*\) => .*/\1/p' messages.rs)
one() { n=$1; mkdir $d/$n; { cat messages.rs; echo "const CASE: u32 = $n;"; } > $d/$n/messages.rs
  ( cd $d/$n; $cc $FLAGS --edition 2021 ${target:+--target $target} messages.rs -o m 2> e ) || { echo "$n: not compiled: $(head -3 $d/$n/e)"; return; }
  ( $d/r $n; echo "exit $?" ) 2>&1 | norm > $d/$n/r; ( $run $d/$n/m; echo "exit $?" ) 2>&1 | norm > $d/$n/g
  if grep -q '^exit 134' $d/$n/r && grep -q '^exit 13[4-9]' $d/$n/g; then sed -i.b '/^exit/d' $d/$n/[rg]; fi
  # On wasm a program of the real library ends after a panic as after `abort`; what stdout still holds is lost.
  if [ "$run" ] && grep -q '^exit 134' $d/$n/g; then sed -i.b 's/^.*exit 101$/exit 101/' $d/$n/r; sed -i.b 's/^exit 134/exit 101/' $d/$n/g; fi
  cmp -s $d/$n/r $d/$n/g && echo ok || { echo "$n: differs"; diff $d/$n/r $d/$n/g | head -12; }; }
export -f one norm; export cc target run d FLAGS; all=$(for i in $all; do [[ "$none" == *" $i "* ]] || echo $i; done); printf '%s\n' $all | xargs -P ${JOBS:-4} -I{} bash -c 'one {}' > $d/o 2>/dev/null
grep -v '^ok$' $d/o; n=$(grep -c '^ok$' $d/o); w=$(echo "$all" | wc -l); echo "messages ${target:-here}: $n of $((w)) as rustc${none:+, $(wc -w <<< "$none" | tr -d ' ') not comparable without checks}"; [ $n = $((w)) ]
