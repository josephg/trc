#!/bin/bash
# check.sh [--codes] COMPILER [files..] : the compiler must reject every program here (or the given ones): exit with
# status 1 and a message on stderr, within 5 s, without a signal, a panic (101) or an output file.
# COMPILER is run as `COMPILER in.rs -o out`. --codes, for rustc: also compare the error codes with the first line. Most errors
# about macros have no code; rustc must then give none.
# rustc needs a wrapper that adds `--edition 2021`: 5 of the programs are fine or fail otherwise in edition 2015.
# Prints one line per bad case and a count; exit status 1 if there was any.
codes=; [ "$1" = --codes ] && { codes=1; shift; }
cc=$1; shift
d=$(cd "$(dirname "$0")" && pwd)
[ $# = 0 ] && set -- "$d"/*.rs
t=$(mktemp -d) || exit 2
good=0 bad=0
for f in "$@"; do
  n=$(basename "$f" .rs)
  perl -e '$p = fork; if (!$p) { setpgrp; exec @ARGV or exit 127 } $SIG{ALRM} = sub { kill 9, -$p; waitpid $p, 0; exit 124 }; alarm 5; waitpid $p, 0; exit(($? & 127) ? 128 + ($? & 127) : $? >> 8)' \
    "$cc" "$f" -o "$t/$n" >"$t/out" 2>"$t/err"
  r=$?
  case $r in
    0) m=ACCEPTED ;;
    1) m= ;;
    124) m="TIMEOUT" ;;
    101) m="PANIC $(grep -m1 panicked "$t/err")" ;;
    *) m="STATUS $r" ;;
  esac
  [ -z "$m" ] && [ ! -s "$t/err" ] && m="NO MESSAGE"
  [ -z "$m" ] && [ -e "$t/$n" ] && m="OUTPUT FILE"
  want=$(sed -n '1s|^// \(E[E0-9 ]*\):.*|\1|p' "$f")
  if [ -z "$m" ] && [ -n "$codes" ]; then
    got=$(grep -oE '^error\[E[0-9]+\]' "$t/err" | grep -oE 'E[0-9]+' | sort -u | tr '\n' ' ')
    [ "$got" = "${want:+$want }" ] || m="CODES $got"
  fi
  if [ -n "$m" ]; then bad=$((bad + 1)); echo "$n: $m   ($(sed -n '1s|^// ||p' "$f"))"; else good=$((good + 1)); fi
done
rm -rf "$t"
echo "$good rejected as they should be, $bad bad"
[ $bad = 0 ]
