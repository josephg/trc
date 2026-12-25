#!/bin/bash
# cargo.sh COMPILER : `RUSTC=COMPILER cargo` for the workspace in tests/cargo: build, build again after a change, check, run; test; an error must be cargo's error.
. "$(dirname "$0")/../tools/rustversion.sh"
export RUSTUP_AUTO_INSTALL=0
unset RUSTC_BOOTSTRAP # build scripts look at it
tests=$(cd "$(dirname "$0")" && pwd)
cc=$(cd "$(dirname "$1")" && pwd)/$(basename "$1"); T=$(mktemp -d); cp -R "$(dirname "$0")/cargo" $T/ws; cd $T/ws || exit 1; ulimit -t 20
export RUSTC=$cc CARGO_TARGET_DIR=$T/target CARGO_NET_OFFLINE=true CARGO_TERM_COLOR=never RUSTFLAGS= ; unset RUSTC_WRAPPER
bad() { echo "BAD cargo: $1"; tail -20 $T/log; rm -rf "$T"; exit 1; }
c() { perl -e 'alarm 60; exec @ARGV' cargo "$@" > $T/log 2>&1; }
c build || bad build; [ "$($T/target/debug/app | tr '\n' ' ')" = "30 5 10 " ] || bad "output"
c build && ! grep -q Compiling $T/log || bad "builds again though nothing changed"
# A library must not be newer than what is written after it: cargo would make that again.
echo 'pub fn f() {}' > $T/l.rs; for i in 1 2 3 4 5; do $cc --crate-type lib --crate-name l $T/l.rs -o $T/libl.rlib && touch $T/after || bad "a library"; [ $T/libl.rlib -nt $T/after ] && bad "a library from the future"; done
# Cargo forces this lint for the crates of a workspace, and reads its answer; nothing else may be told.
echo '#![allow(warnings)] pub fn g(x: u8) {}' > $T/none.rs; $cc --crate-type lib --error-format=json --cap-lints allow --force-warn=unused_crate_dependencies --extern l=$T/libl.rlib $T/none.rs -o $T/libnone.rlib 2> $T/log
grep -q '"message":"extern crate `l` is unused in crate `none`","code":{"code":"unused_crate_dependencies"' $T/log && [ "$(grep -c '"level":"warning"' $T/log)" -le 2 ] || bad "unused_crate_dependencies"
mkdir -p $T/one/src; printf '[package]\nname = "one"\nversion = "0.1.0"\nedition = "2021"\n[dependencies]\na = { path = "%s/ws/a" }\n[workspace]\n' "$T" > $T/one/Cargo.toml; echo 'fn main() {}' > $T/one/src/main.rs
(cd $T/one && c build) || bad "a program that does not use its dependency"; grep -q 'unused dependency `a`' $T/log && ! grep -q 'unused_crate_dependencies' $T/log || bad "an unused dependency"
sleep 1; sed 's/x \* 10/x * 100/' a/src/m.rs > $T/m && cp $T/m a/src/m.rs; c build || bad "after a change"
[ "$(grep -c Compiling $T/log)" = 3 ] || bad "a change must make 3 crates new"; [ "$($T/target/debug/app | tr '\n' ' ')" = "300 5 100 " ] || bad "output after a change"
c check || bad check; c run --release || bad "run --release"; grep -q '^300$' $T/log || bad "output of run --release"
# As `autocfg` tries things: without a real result, but it must tell what does not compile.
mkdir $T/probe; probe() { echo "$1" | $cc --crate-name p --crate-type=lib --out-dir $T/probe --emit=llvm-ir - 2> $T/log; }
probe 'pub fn p() { let _ = 1u8.count_ones(); }' && [ -s $T/probe/p.ll ] || bad "a probe"; probe 'pub type P = u7;' && bad "a probe that fails"
# As the build script of `cpufeatures` asks: names from the second line to the first empty one, of Linux on each machine.
features() { $cc --print target-features --target "$1" | sed '1d; /^$/,$d' | grep -qx " *$2"; }
features aarch64-unknown-linux-gnu sha3 && features x86_64-unknown-linux-gnu avx2 && ! features x86_64-unknown-linux-gnu fpmr || bad "--print target-features"
[ "$($cc --print host-tuple)" = "$($cc -vV | sed -n 's/^host: //p')" ] || bad "--print host-tuple"
# `cargo test`: two pass, then one fails.
echo '#[cfg(test)] mod t { use super::*; #[test] fn one() { m::say(1); } #[test] #[should_panic(expected = "text")] fn two() { panic!("some text") } }' >> a/src/lib.rs
c test -p a --lib || bad test; grep -q '^test t::one ... ok' $T/log && grep -q '^test t::two - should panic ... ok' $T/log && grep -q '^test result: ok. 2 passed; 0 failed' $T/log || bad "output of test"
echo '#[test] fn three() { assert_eq!(1, 2); }' >> a/src/lib.rs; c test -p a --lib && bad "a test that fails is not seen"; grep -q '^test result: FAILED. 2 passed; 1 failed' $T/log || bad "output of a test that fails"
c test -p a --lib t:: || bad "a filter"
echo 'pub fn no() -> i32 { "x" }' >> a/src/lib.rs; c build && bad "an error is not seen"; grep -q 'mismatched types' $T/log && grep -q -- '--> a/src/lib.rs:4:22' $T/log || bad "message"
# A crate of macros has tests too: cargo then does not say what kind of crate it is.
mkdir -p $T/pm/src; printf '[package]\nname = "pm"\nversion = "1.0.0"\nedition = "2021"\n[lib]\nproc-macro = true\n[workspace]\n' > $T/pm/Cargo.toml; cat > $T/pm/src/lib.rs <<'E'
use proc_macro::TokenStream;
#[proc_macro] pub fn seven(_: TokenStream) -> TokenStream { text().parse().unwrap() }
#[proc_macro_attribute] pub fn same(_: TokenStream, i: TokenStream) -> TokenStream { i }
#[proc_macro_derive(Nothing, attributes(x))] pub fn nothing(_: TokenStream) -> TokenStream { TokenStream::new() }
fn text() -> String { "7".into() }
#[test] fn of_text() { assert_eq!(text(), "7"); }
E
cd $T/pm && c test --lib || bad "tests of a crate of macros"; grep -q '^test of_text ... ok' $T/log || bad "output of tests of a crate of macros"; cd $T/ws
# A macro asks for the package that calls it, also where a body of a library is compiled with the program, or the library again.
cp -R "$tests/cargo_macros" $T/macros; cd $T/macros || exit 1
c run -q || bad "macros"; grep -q '^app of app, one of one, two of two, one of one, two of two$' $T/log || bad "the environment of macros"
rm -rf "$T"; echo "cargo: ok"
