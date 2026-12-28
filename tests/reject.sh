#!/bin/bash
# tests/reject.sh COMPILER files.. : each program must be rejected by rustc and, with an ordinary error, by COMPILER. It may be a directory with a main.rs.
# A line `// rustc: FLAGS` has flags for rustc alone, `// flags: FLAGS` for both, `// edition: YEAR` the edition, else 2021. A rustc that is killed has not rejected anything.
# Each line marked `//~ ERROR` (or `//~^ ERROR` below it) must have an error of COMPILER. Known gaps are in tests/reject_lines.txt: `FILE:LINE what rustc says`; if all marked lines of a program are gaps, COMPILER may accept it. `FILE:0 ..` is a program that rustc accepts and COMPILER does not. One that is no gap any more must go from there. How many there are is told at the end, as is how many files have errors in lines without a mark.
# NO_ORACLE=1: without rustc, on a machine that has none or another one, where the answers are compared with those of one that has (tools/freebsd_host.sh).
# It writes long names of types to a file next to the output, of one test 1.8 GB: a limit, and a directory that goes away.
# The images of the library are larger, so they are made before.
. "$(dirname "$0")/../tools/rustversion.sh"
export RUSTC_BOOTSTRAP=1 # some of the tests need a feature
cc=$1; shift; export cc known="$(dirname "$0")/reject_lines.txt"; $cc --make-std > /dev/null 2>&1; ulimit -t 20 -f 100000
# Where the borrow checker is off, which it is unless DERUST_BORROWCK turns it on, the programs in tests/needs_borrowck.txt are left out: only it rejects them. Those are `NOT RUN`, not `ok`.
case ${DERUST_BORROWCK:-no} in no|off) false;; esac || without=$(cat "$(dirname "$0")/needs_borrowck.txt"); export without
one() { [ -z "$without" ] || ! grep -qxF "$1" <<<"$without" || { echo "NOT RUN $1: only the borrow checker rejects it"; return; }
  [ -d "$1" ] && set -- "$1/main.rs"; edition=$(sed -n 's|^// edition: *\([0-9]*\).*|\1|p' "$1" | head -1); d=$(mktemp -d); trap 'rm -rf "$d"' EXIT; o=$d/o
  gaps=$(sed -n "s|^$1:\([0-9]*\) .*|\1|p" "$known" | sort -u); marked=$(awk '/\/\/~\^* ERROR/ { t = $0; sub(/.*\/\/~/, "", t); sub(/ ERROR.*/, "", t); print NR - length(t) }' "$1" | sort -u)
  [ "$NO_ORACLE" ] || { RUSTC_ICE=0 RUSTC_BOOTSTRAP=1 rustc --edition ${edition:-2021} -A warnings $(sed -n 's|^// rustc: ||p;s|^// flags: ||p' "$1") --emit=obj "$1" -o $o 2>/dev/null; r=$?
  [ "$gaps" = 0 ] && [ $r != 0 ] && { echo "FAIL $1: rustc rejects it, but it is in $known as valid"; exit; }
  [ "$gaps" != 0 ] && [ $r = 0 ] && { echo "ORACLE-ACCEPTS $1"; exit; }; [ $r -ge 128 ] && { echo "ORACLE-KILLED $1: exit $r"; exit; }; }
  for j in 1 8; do e=$(perl -e 'alarm 10; exec @ARGV' $cc ${edition:+--edition $edition} $(sed -n 's|^// flags: ||p' "$1") "$1" -o $o -j $j 2>&1); r=$?
    if [ $r = 0 ] && [ "$gaps" ]; then
      [ "$gaps" = 0 ] && { echo "FAIL $1: accepted now, take it from $known"; exit; }
      [ "$marked" = "$gaps" ] && { echo "ok $1: accepted, a known gap"; exit; }
    fi
    case "$r $e" in "1 error: internal"*|"1 error: unsupported"*) echo "FAIL $1: $e"; exit;; "1 error: "*|"1 error["*) ;; *) echo "FAIL $1: exit $r $e"; exit;; esac
    case $e in *"the compiler crashed while it looked for other errors"*) echo "FAIL $1: ${e##*error: the compiler}"; exit;; esac
    case $e in *"the compiler could not decide something while"*) [ $j = 1 ] && echo "$1" >> "$undecided";; esac
    # The same errors with any number of threads
    [ $j = 1 ] && first=$e; [ "$e" = "$first" ] || { echo "FAIL $1: with -j $j not as with -j 1: $e"; exit; }; done
  if [ "$marked" ]; then
    told=$(sed -n '/^error/{n;s/^ *--> .*:\([0-9]*\):[0-9]*$/\1/p;}' <<<"$e" | sort -u)
    missing=$(comm -23 <(comm -23 <(echo "$marked") <(echo "$told")) <(echo "$gaps") | xargs)
    [ -z "$missing" ] || { echo "FAIL $1: no error is told in line $missing"; exit; }
    mended=$(comm -12 <(echo "$gaps") <(echo "$told") | xargs)
    [ -z "$mended" ] || { echo "FAIL $1: no gap any more, take it from $known: line $mended"; exit; }
    [ -z "$(comm -13 <(echo "$marked") <(echo "$told"))" ] || echo "$1" >> "$unmarked"
  fi
  echo "ok $1: $(head -1 <<<"$e")"; }
export -f one
unmarked=$(mktemp) undecided=$(mktemp); export unmarked undecided
printf '%s\n' "$@" | xargs -P ${JOBS:-4} -I{} bash -c 'one {}' | sort
echo "$(grep -c '^tests/' "$known") known gaps; $(sort -u "$unmarked" | wc -l | xargs) files have errors in lines without a mark" >&2
[ ! -s "$undecided" ] || echo "in $(sort -u "$undecided" | wc -l | xargs) files something was not decided beside the errors: $(sort -u "$undecided" | head -5 | xargs) .." >&2
rm -f "$unmarked" "$undecided"
