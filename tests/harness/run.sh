#!/bin/bash
# tests/harness/run.sh COMPILER [TARGET RUNNER]: the program that `--test` makes prints what that of rustc does and ends the same way, for each line of arguments below.
# The time and the number of a thread are left out. On wasm, where a test that fails ends the program, only some of them.
. "$(dirname "$0")/../../tools/rustversion.sh"
cd "$(dirname "$0")" || exit 1; ulimit -t 20; cc=$1 target=$2 run=$3; d=$(mktemp -d); trap 'rm -rf "$d"' EXIT; bad=0 n=0; export RUST_BACKTRACE=0 RUST_TEST_THREADS=1 TERM=xterm; [ -z "$run" ] || unset TERM # which a program for wasm cannot ask for
rustc --edition 2021 -A warnings --test tests.rs -o $d/r || exit 1
$cc --edition 2021 ${target:+--target $target} --test tests.rs -o $d/m || exit 1
norm() { sed -E 's/finished in [0-9.]+s/finished in T/; s/^(thread .*) \([0-9]+\)/\1/'; }
while read -r a; do
  [ "$run" ] && [[ $a != wasm* ]] && continue; a=${a#wasm }; n=$((n + 1))
  # `quits` ends the whole program: it has a check of its own below.
  { $d/r --skip quits $a 2> $d/re; echo "exit $?"; } | norm > $d/ro; { $run $d/m --skip quits $a 2> $d/ge; echo "exit $?"; } | norm > $d/go
  diff $d/ro $d/go > $d/x && diff <(norm < $d/re) <(norm < $d/ge) >> $d/x || { echo "harness, arguments \`$a\`:"; head -12 $d/x; bad=1; }
done <<'L'

-q
--ignored
--include-ignored
wasm --list
wasm --list --format terse
wasm --list zoo t::
wasm zoo
wasm -q zoo
wasm zoo --nocapture
sp res --skip sp3
wasm --exact zoo::zebra
wasm --exact zebra
--show-output res a1
--nocapture a1
--nocapture sp
--nocapture lines
wasm --color always zoo
wasm --bogus
wasm --format json
wasm --test-threads 0
wasm --test-threads
wasm --ignored --include-ignored
wasm --test-threads=2 --skip=zoo::inner zoo
wasm -- zoo
wasm --skip e --skip s --skip a --skip b
L
# With the real library a test that ends the program ends it as with rustc.
if [ ! "$run" ]; then
  n=$((n + 1))
  for p in r m; do { $d/$p quits 2> /dev/null; echo "exit $?"; } | norm > $d/quits.$p; done
  diff $d/quits.r $d/quits.m || { echo "harness: a test that ends the program"; bad=1; }
fi
if [ ! "$run" ]; then for t in '' dumb; do n=$((n + 1)); cmp -s <(TERM=$t $d/r --color always zoo | norm) <(TERM=$t $d/m --color always zoo | norm) || { echo "harness: colours with TERM=$t"; bad=1; }; done; fi
# Rejected by both.
while read -r a; do n=$((n + 1)); echo "$a" > $d/e.rs
  rustc -A warnings --test $d/e.rs -o $d/e 2> /dev/null && { echo "harness: rustc accepts $a"; bad=1; }
  e=$($cc ${target:+--target $target} --test $d/e.rs -o $d/e 2>&1); [[ $? = 1 && $e = error[:[]* && $e != "error: unsupported"* && $e != "error: internal"* ]] || { echo "harness: $a: $e"; bad=1; }
done <<'L'
#[test] fn a(x: u8) {}
#[test] fn a<T>() {}
#[test] fn a() -> u8 { 0 }
#[test] #[should_panic] fn a() -> Result<(), u8> { Ok(()) }
struct S; impl S { #[test] fn a() {} }
#[test] async fn a() {}
#[cfg(test)] mod m { fn a() { nothing(); } }
#[test] fn a() { let x: u8 = ""; }
L
# With `#![no_main]` the `main` of the program runs, not the tests; without a `main` it does not link. Not on wasm, where rustc's output for this machine says nothing.
if [ ! "$run" ]; then
  n=$((n + 2)); rm -f $d/or $d/om
  rustc --edition 2021 -A warnings --test own_main.rs -o $d/or && $cc --edition 2021 ${target:+--target $target} --test own_main.rs -o $d/om || { echo "harness, own_main.rs: not compiled"; bad=1; }
  for p in or om; do { $d/$p 2>&1; echo "exit $?"; } > $d/$p.out; done
  grep -q '^exit 3$' $d/or.out && diff $d/or.out $d/om.out || { echo "harness, own_main.rs"; bad=1; }
  printf '#![no_main]\n#[test] fn a() {}\n' > $d/e.rs
  rustc -A warnings --test $d/e.rs -o $d/e 2> /dev/null && { echo "harness: rustc links a test without a main"; bad=1; }
  e=$($cc ${target:+--target $target} --test $d/e.rs -o $d/e 2>&1); [[ $? = 1 && $e = "error: undefined symbol: \`main\`"* ]] || { echo "harness: a test without a main: $e"; bad=1; }
fi
# Crates of their own, each with its tests.
for f in also_*.rs; do n=$((n + 1)); rm -f $d/ar $d/am
  RUSTC_BOOTSTRAP=1 rustc --edition 2021 -A warnings --test $f -o $d/ar && RUSTC_BOOTSTRAP=1 $cc --edition 2021 ${target:+--target $target} --test $f -o $d/am 2> $d/x || { echo "harness, $f: not compiled: $(head -3 $d/x)"; bad=1; continue; }
  { $d/ar 2>&1; echo "exit $?"; } | norm > $d/ro; { $run $d/am 2>&1; echo "exit $?"; } | norm > $d/go; diff $d/ro $d/go > $d/x || { echo "harness, $f:"; head -12 $d/x; bad=1; }
done
echo "harness ${target:-here}: $n cases, $bad bad"; exit $bad
