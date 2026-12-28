#!/bin/bash
# asserts.sh FILES.. : builds the compiler with its debug assertions, among them that no table is read outside of its bounds, and has it compile each
# file with -j 2 and the options of its line `// flags: ..`. Whether the file is accepted does not matter here, only that no assertion fails, no body breaks a rule of verify.rs, and the compiler does not crash; but at least $MADE of them have to compile, if that is given. That
# no number overflows is checked too: what wraps on purpose says so. At most $JOBS at once. With --build it only builds, which takes more than 20 s of CPU time;
# with $BUILT it does not, and fails if the source has changed since: run checks in a worktree that nobody edits.
export RUSTC_BOOTSTRAP=1 # some of the tests need a feature
cd "$(dirname "$0")/.."; T=$(mktemp -d); trap 'rm -rf $T' EXIT
A=core/target/asserts/debug/derust
if [ "$BUILT" ]; then [ -x $A ] && [ -z "$(find core/src core/build.rs core/Cargo.toml core/Cargo.lock -newer $A 2>&1)" ] || { echo "BUILD FAILED: $A is older than the source"; exit 1; }
else (cd core && CARGO_TARGET_DIR=target/asserts cargo build 2>&1 | grep -E '^error' -A9 && exit 1; exit 0) || { echo "BUILD FAILED"; exit 1; }; fi
[ "$1" = --build ] && exit 0
cp $A $T/derust; export T
# Images of the library are made by this compiler, not taken from another one: making them is a test, too.
# $ASSERTS_CACHE: a directory for them that several calls share.
export DERUST_CACHE=${ASSERTS_CACHE:-$T/std}
one() {
  n=$T/$(tr / _ <<< "$1"); m=$1; [ -d "$1" ] && m=$1/main.rs
  own=$(sed -n '1s,^// flags: ,,p' "$m")
  perl -e 'alarm 60; exec @ARGV' $T/derust $FLAGS $own "$m" -j 2 -o $n.out > $n.log 2>&1; r=$?
  if grep -q 'internal: ' $n.log; then echo "BAD $1: $(grep -m1 'internal: ' $n.log | cut -c1-600)"; elif grep -q 'panicked at src/' $n.log; then echo "BAD $1: $(grep -A1 'panicked at src/' $n.log | head -2 | tr '\n' ' ')"; elif [ $r -gt 100 ]; then echo "BAD $1: exit $r"; elif [ $r = 0 ]; then echo "ok made"; else echo "ok rejected"; fi
  rm -rf $n.*
}
export -f one
# The places of all tokens of the library, once: they do not depend on the program. Its images are made before: with the places that takes minutes.
echo 'fn main() {}' > $T/lib.rs; for o in "" "$FLAGS"; do perl -e 'alarm 600; exec @ARGV' $T/derust $o $T/lib.rs -o $T/lib.out > $T/lib.log 2>&1; DERUST_PLACES=1 perl -e 'alarm 60; exec @ARGV' $T/derust $o $T/lib.rs -j 2 -o $T/lib.out > $T/lib.log 2>&1 || { echo "BAD places of the library: $(head -3 $T/lib.log | tr '\n' ' ')"; exit 1; }; done
[ $# = 0 ] && { echo "the library is right, and there are no files"; exit 0; }
printf '%s\0' "$@" | xargs -0 -n 1 -P ${JOBS:-4} bash -c 'one "$0"' > $T/all
grep -v '^ok' $T/all; n=$(grep -c '^ok' $T/all); made=$(grep -c '^ok made' $T/all); echo "no assertion failed: $n of $# ok, $made of them compile"
[ $made -ge ${MADE:-0} ] || { echo "FAIL: with $MADE or more this has seen what it is for"; exit 1; }; [ $n = $# ]
