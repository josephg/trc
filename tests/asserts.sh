#!/bin/bash
# asserts.sh FILES.. : builds the compiler with its debug assertions, among them that no table is read outside of its bounds, and has it compile each
# file with -j 2. Whether the file is accepted does not matter here, only that no assertion fails and the compiler does not crash. Arithmetic wraps
# on purpose in many places, so overflow is not checked. At most $JOBS at once. With --build it only builds, which takes more than 20 s of CPU time;
# with $BUILT it does not, and fails if the source has changed since: run checks in a worktree that nobody edits.
cd "$(dirname "$0")/.."; T=$(mktemp -d); trap 'rm -rf $T' EXIT
A=core/target/asserts/debug/derust
if [ "$BUILT" ]; then [ -x $A ] && [ -z "$(find core/src core/build.rs core/Cargo.toml core/Cargo.lock -newer $A 2>&1)" ] || { echo "BUILD FAILED: $A is older than the source"; exit 1; }
else (cd core && CARGO_PROFILE_DEV_OVERFLOW_CHECKS=false CARGO_TARGET_DIR=target/asserts cargo build 2>&1 | grep -E '^error' -A9 && exit 1; exit 0) || { echo "BUILD FAILED"; exit 1; }; fi
A=$PWD/$A; export A T
if [ "$1" = --build ]; then # with it the images of the real library, which take longer than a test may; $REAL_ARGS: options for that library
  echo 'fn main() {}' > $T/e.rs; for o in "" -O; do $A --std real $REAL_ARGS $o $T/e.rs -o $T/e || { echo "BUILD FAILED: the images of the real library"; exit 1; }; done; exit 0; fi
one() {
  n=$T/$(tr / _ <<< "$1"); m=$1; [ -d "$1" ] && m=$1/main.rs
  perl -e 'alarm 60; exec @ARGV' $A $FLAGS "$m" -j 2 -o $n.out > $n.log 2>&1; r=$?
  if grep -q 'panicked at src/' $n.log; then echo "BAD $1: $(grep -A1 'panicked at src/' $n.log | head -2 | tr '\n' ' ')"; elif [ $r -gt 100 ]; then echo "BAD $1: exit $r"; else echo ok; fi
  rm -rf $n.*
}
export -f one
# The places of all tokens of the library, once: they do not depend on the program.
echo 'fn main() {}' > $T/lib.rs; for o in "" "$FLAGS"; do DERUST_PLACES=1 perl -e 'alarm 60; exec @ARGV' $A $o $T/lib.rs -j 2 -o $T/lib.out > $T/lib.log 2>&1 || { echo "BAD places of the library: $(head -3 $T/lib.log | tr '\n' ' ')"; exit 1; }; done
printf '%s\0' "$@" | xargs -0 -n 1 -P ${JOBS:-4} bash -c 'one "$0"' > $T/all
grep -v '^ok' $T/all; n=$(grep -c '^ok' $T/all); echo "no assertion failed: $n of $# ok"; [ $n = $# ]
