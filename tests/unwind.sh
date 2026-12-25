#!/bin/bash
# tests/unwind.sh COMPILER [FILES..]: with `-C panic=unwind`, and with abort where the test says so, stdout, stderr and exit code of tests/unwind/*.rs (or FILES) are those with rustc, but for the number of the
# thread, places within its library and its list of frames; the bytes are the same with one thread and with several. Only where that is supported: not on wasm. FLAGS: more options for ours.
. "$(dirname "$0")/../tools/rustversion.sh"
export RUSTC_BOOTSTRAP=1 # some of the tests need a feature
cd "$(dirname "$0")/.."; ulimit -t 20 -c 0; export cc=$1 RUST_BACKTRACE=0; shift; [ $# != 0 ] || set -- tests/unwind/*.rs; export d=$(mktemp -d); trap 'rm -rf "$d"' EXIT
. tests/oracle.sh; export on=$(checks $cc $FLAGS)
norm() { sed -E "s/^thread 'main' \([0-9]+\)/thread 'main'/; s/panicked at (\/|library).*:\$/panicked at LIBRARY:/; /^stack backtrace:/d; /^ +[0-9]+: /d; /^ +at /d"; }
# A test may say `// edition: 2018`.
one() { f=$1 n=$d/$(basename $1 .rs); ed=$(sed -n 's,^// edition: ,,p' $f); ed="--edition ${ed:-2021}"; rustc $ed -A warnings $on $f -o $n.r 2> $n.e || { echo "$f: rustc rejects it"; return; }
  $cc $ed $FLAGS -C panic=unwind $f -o $n.d 2> $n.e && $cc $ed $FLAGS -C panic=unwind -j 1 $f -o $n.1 || { echo "$f: not compiled: $(head -3 $n.e)"; return; }
  cmp $n.d $n.1 || return
  for x in r d; do ( $n.$x > $n.$x.out 2> $n.$x.err; echo "exit $?" >> $n.$x.out ) 2> /dev/null; norm < $n.$x.err >> $n.$x.out; done
  if grep -q '^// Also with abort' $f; then
    rustc $ed -A warnings $on -C panic=abort $f -o $n.r && $cc $ed $FLAGS -C panic=abort $f -o $n.d || return
    for x in r d; do ( $n.$x > $n.o 2> $n.e; echo "exit $?" >> $n.o ) 2> /dev/null; { cat $n.o; norm < $n.e; } >> $n.$x.out; done
  fi
  cmp -s $n.r.out $n.d.out && echo ok || { echo "$f: differs"; diff -a $n.r.out $n.d.out | head -12; }; }
export FLAGS; export -f one norm; printf '%s\n' "$@" | xargs -P ${JOBS:-3} -I{} bash -c 'one {}' > $d/o 2>&1; grep -v '^ok$' $d/o; n=$(grep -c '^ok$' $d/o); echo "unwinding: $n of $# as rustc"
# A program that unwinds cannot use a library made to abort; the other way round it can.
echo 'pub fn f() {}' > $d/l.rs; echo 'fn main() { l::f() }' > $d/u.rs; mix() { $cc $FLAGS -C panic=$1 --crate-type lib --crate-name l $d/l.rs -o $d/libl.rlib && $cc $FLAGS -C panic=$2 --extern l=$d/libl.rlib $d/u.rs -o $d/u 2>&1; }
mix unwind abort && ! mix abort unwind > $d/o && grep -q 'requires panic strategy `abort`' $d/o || { echo "crates that end in different ways: not as rustc"; exit 1; }
# What is usual on each target, and what is asked for.
for t in $($cc --print target-list); do for p in "" "-C panic=abort"; do for c in rustc "$cc"; do echo "$t $p $($c --print cfg --target $t $p | grep '^panic')"; done | uniq | tail -n +2; done; done > $d/o; [ ! -s $d/o ] || { cat $d/o; echo "cfg(panic): not as rustc"; exit 1; }
[ $n = $# ]
