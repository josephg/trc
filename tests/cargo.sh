#!/bin/bash
# cargo.sh COMPILER : `RUSTC=COMPILER cargo` for the workspace in tests/cargo: build, build again after a change, check, run; an error must be cargo's error.
cc=$(cd "$(dirname "$1")" && pwd)/$(basename "$1"); T=$(mktemp -d); cp -R "$(dirname "$0")/cargo" $T/ws; cd $T/ws; ulimit -t 20
export RUSTC=$cc CARGO_TARGET_DIR=$T/target CARGO_NET_OFFLINE=true CARGO_TERM_COLOR=never RUSTFLAGS= ; unset RUSTC_WRAPPER
bad() { echo "BAD cargo: $1"; tail -20 $T/log; rm -rf "$T"; exit 1; }
c() { perl -e 'alarm 60; exec @ARGV' cargo "$@" > $T/log 2>&1; }
c build || bad build; [ "$($T/target/debug/app | tr '\n' ' ')" = "30 5 10 " ] || bad "output"
c build && ! grep -q Compiling $T/log || bad "builds again though nothing changed"
# A library must not be newer than what is written after it: cargo would make that again.
echo 'pub fn f() {}' > $T/l.rs; for i in 1 2 3 4 5; do $cc --crate-type lib --crate-name l $T/l.rs -o $T/libl.rlib && touch $T/after || bad "a library"; [ $T/libl.rlib -nt $T/after ] && bad "a library from the future"; done
sleep 1; sed 's/x \* 10/x * 100/' a/src/m.rs > $T/m && cp $T/m a/src/m.rs; c build || bad "after a change"
[ "$(grep -c Compiling $T/log)" = 3 ] || bad "a change must make 3 crates new"; [ "$($T/target/debug/app | tr '\n' ' ')" = "300 5 100 " ] || bad "output after a change"
c check || bad check; c run --release || bad "run --release"; grep -q '^300$' $T/log || bad "output of run --release"
echo 'pub fn no() -> i32 { "x" }' >> a/src/lib.rs; c build && bad "an error is not seen"; grep -q 'mismatched types' $T/log && grep -q -- '--> a/src/lib.rs:2:22' $T/log || bad "message"
rm -rf "$T"; echo "cargo: ok"
