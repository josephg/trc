#!/bin/bash
# tests/reject.sh COMPILER files.. : each program must be rejected by rustc and, with an ordinary error, by COMPILER. It may be a directory with a main.rs.
# A line `// rustc: FLAGS` has flags for rustc alone, `// flags: FLAGS` for both. A rustc that is killed has not rejected anything.
# NO_ORACLE=1: without rustc, on a machine that has none or another one, where the answers are compared with those of one that has (tools/freebsd_host.sh).
# It writes long names of types to a file next to the output, of one test 1.8 GB: a limit, and a directory that goes away.
# The images of the library are larger, so they are made before.
. "$(dirname "$0")/../tools/rustversion.sh"
export RUSTC_BOOTSTRAP=1 # some of the tests need a feature
cc=$1; shift; export cc; $cc --make-std > /dev/null 2>&1; ulimit -t 20 -f 100000
one() { [ -d "$1" ] && set -- "$1/main.rs"; d=$(mktemp -d); trap 'rm -rf "$d"' EXIT; o=$d/o
  [ "$NO_ORACLE" ] || { RUSTC_ICE=0 RUSTC_BOOTSTRAP=1 rustc --edition 2021 -A warnings $(sed -n 's|^// rustc: ||p;s|^// flags: ||p' "$1") --emit=obj "$1" -o $o 2>/dev/null; r=$?
  [ $r = 0 ] && { echo "ORACLE-ACCEPTS $1"; exit; }; [ $r -ge 128 ] && { echo "ORACLE-KILLED $1: exit $r"; exit; }; }
  for j in 1 8; do e=$(perl -e 'alarm 10; exec @ARGV' $cc $(sed -n 's|^// flags: ||p' "$1") "$1" -o $o -j $j 2>&1); r=$?
    case "$r $e" in "1 error: internal"*|"1 error: unsupported"*) echo "FAIL $1: $e"; exit;; "1 error: "*|"1 error["*) ;; *) echo "FAIL $1: exit $r $e"; exit;; esac
    # The same errors with any number of threads
    [ $j = 1 ] && first=$e; [ "$e" = "$first" ] || { echo "FAIL $1: with -j $j not as with -j 1: $e"; exit; }; done
  # `//~ ERROR` marks the lines where the error may be told, if the test is about that.
  lines=$(grep -n '//~ ERROR' "$1" | cut -d: -f1)
  if [ "$lines" ]; then
    told=$(sed -n 's/^ *--> .*:\([0-9]*\):[0-9]*$/\1/p' <<<"$e" | head -1)
    grep -qx "$told" <<<"$lines" || { echo "FAIL $1: the error is told in line $told"; exit; }
  fi
  echo "ok $1: $(head -1 <<<"$e")"; }
export -f one
printf '%s\n' "$@" | xargs -P ${JOBS:-4} -I{} bash -c 'one {}' | sort
