#!/bin/bash
# tests/unwind.sh COMPILER [FILES..]: with `-C panic=unwind`, stdout, stderr and exit code of tests/unwind/*.rs (or FILES) are those with rustc, but for the number of the
# thread, places within its library and its list of frames; the bytes are the same with one thread and with several. Only where that is supported: not on wasm. FLAGS: more options for ours.
cd "$(dirname "$0")/.."; ulimit -t 20 -c 0; export cc=$1 RUST_BACKTRACE=0; shift; [ $# != 0 ] || set -- tests/unwind/*.rs; export d=$(mktemp -d); trap 'rm -rf "$d"' EXIT
norm() { sed -E "s/^thread 'main' \([0-9]+\)/thread 'main'/; s/panicked at (\/|library).*:\$/panicked at LIBRARY:/; /^stack backtrace:/d; /^ +[0-9]+: /d; /^ +at /d"; }
one() { f=$1 n=$d/$(basename $1 .rs); rustc --edition 2021 -A warnings -C debug-assertions=on $f -o $n.r 2> $n.e || { echo "$f: rustc rejects it"; return; }
  $cc $FLAGS -C panic=unwind $f -o $n.d 2> $n.e && $cc $FLAGS -C panic=unwind -j 1 $f -o $n.1 || { echo "$f: not compiled: $(head -3 $n.e)"; return; }
  cmp $n.d $n.1 || return
  for x in r d; do ( $n.$x > $n.$x.out 2> $n.$x.err; echo "exit $?" >> $n.$x.out ) 2> /dev/null; norm < $n.$x.err >> $n.$x.out; done
  # Also without unwinding: rustc's then ends with 134, ours with 101.
  if grep -q '^// Also with abort' $f; then
    rustc --edition 2021 -A warnings -C panic=abort $f -o $n.r && $cc $FLAGS -C panic=abort $f -o $n.d || return
    for x in r d; do ( $n.$x > $n.o 2> $n.e; echo "exit $?" | sed 's/134/101/' >> $n.o ) 2> /dev/null; { cat $n.o; norm < $n.e; } >> $n.$x.out; done
  fi
  cmp -s $n.r.out $n.d.out && echo ok || { echo "$f: differs"; diff -a $n.r.out $n.d.out | head -12; }; }
export FLAGS; export -f one norm; printf '%s\n' "$@" | xargs -P ${JOBS:-3} -I{} bash -c 'one {}' > $d/o 2>&1; grep -v '^ok$' $d/o; n=$(grep -c '^ok$' $d/o); echo "unwinding: $n of $# as rustc"; [ $n = $# ]
