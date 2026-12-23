#!/bin/bash
# docs/research/unwind_demo/run.sh [DIR]: builds the trial in DIR (default: a new one, removed at the end) and says whether each case goes as wanted. Seconds; needs a C compiler.
cd "$(dirname "$0")" || exit 1; ulimit -t 20 -c 0; if [ "$1" ]; then d=$1; mkdir -p "$d"; else d=$(mktemp -d); trap 'rm -rf "$d"' EXIT; fi; bad=0
drops=$'drop 3\ndrop 2, caught inside 1: 77\ndrop 1\ncaught 1: 42'
want() { case $1 in ok) echo "$drops"; echo "$drops";; bad) echo "$drops"; echo "$drops"; echo "drop 3"; echo "panic in a destructor during cleanup";;
  cabi) echo "$drops"; echo "$drops"; echo "$drops" | sed '$d'; echo "panic in a function that cannot unwind";; none) echo "$drops"; echo "$drops"; echo "not caught 5";; esac; }
try() { echo "$1: $(${CC:-cc} --version | head -1)"; shift; ${CC:-cc} "$@" -o "$d/demo" || { bad=1; return; }
  for c in ok bad cabi none; do "$d/demo" $c > "$d/out" 2>&1; r=$?; want $c | cmp -s - "$d/out" && [ $r = 0 ] && echo "  $c: as wanted" || { bad=1; echo "  $c: exit $r"; want $c | diff - "$d/out"; }; done; }
case $(uname)-$(uname -m) in
  Darwin-arm64) try "arm64 macOS" -O1 demo.c demo.s;;
  Linux-x86_64|FreeBSD-amd64) for o in -O1 -O2; do try "linked $o" $o -no-pie demo.c demo_x64.s; try "PIE $o" $o -fPIE -pie demo.c demo_x64.s; try "dlopen $o" $o -no-pie -DDL demo.c demo_x64.s -ldl; done;;
  *) echo "no assembly for this machine"; exit 2;; esac
[ $bad = 0 ] && echo "all as wanted"; exit $bad
