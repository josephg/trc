#!/bin/bash
# check.sh [--pgo] [--leaf] : builds (with --pgo the profile-guided binary of tools/pgo.sh), then: differential tests for this host's
# target and for wasm32-wasip1, programs that must be rejected, the tests of tests/spec_*, large outputs, the same output for every thread count and for every cut of the source, also into files, and one hash per target over
# all outputs. --leaf: the same on the Linux machine (tools/host.sh) at the same time, with the working tree as it is, and the hashes of both hosts must agree.
# Nothing runs for FreeBSD here, only its hashes are compared: `REMOTE=HOST tools/freebsd.sh COMPILER` runs the tests on a FreeBSD machine.
# Expected results are kept in target/oracle of the main checkout. A list of tests shorter than it was once is a failure: see the numbers below.
unset REMOTE; export RUSTUP_AUTO_INSTALL=0; cd "$(dirname "$0")/.." || exit 1; T=$(mktemp -d); D=$PWD/core/target/release/derust; pgo= leaf=
for x; do case $x in --pgo) pgo=1;; --leaf) leaf=1;; *) sed -n 2,6p "$0"; exit 2;; esac; done
if [ "$leaf" ]; then dir=${LEAF_DIR:-target/check/$( (git symbolic-ref -q --short HEAD || git rev-parse --short HEAD) | tr / _)} # not "HEAD", which all detached worktrees would share
  { ( . tools/host.sh; put_locks; ssh $host "mkdir -p ~/src/derust/$dir" && rsync -a --delete --exclude target core tools tests $host:src/derust/$dir/ && ssh $host "touch ~/src/derust/$dir/core/src/main.rs; bash -s $dir ${pgo:+--pgo}" <<'R'
cd ~/src/derust || exit 1; r=$PWD; cd "${1:?}" || exit 1; shift; mkdir -p target "$r/target/tmp"; [ -e target/bench ] || ln -s "$r/target/bench" target/bench
export RUSTUP_AUTO_INSTALL=0 CARGO_HOME=$r/target/cargo-home TMPDIR=$r/target/tmp JOBS=12; "$r/busy" timeout 1500 tools/check.sh "$@"
R
  ) > $T/leaf 2>&1; echo "exit $?" >> $T/leaf; } & fi # with the braces: without them only the echo was in the background
M=$(cd "$(git rev-parse --git-common-dir 2>/dev/null || echo .git)/.." 2>/dev/null && pwd); export ORACLE=${ORACLE:-${M:-$PWD}/target/oracle}
[ "$(uname)" = Darwin ] && host=aarch64-apple-darwin || host=x86_64-unknown-linux-gnu
if [ $pgo ]; then D=$PWD/target/pgo/core/derust-pgo; tools/pgo.sh || exit 1; else
(cd core && cargo build --release 2>&1 | grep -E '^(error|warning: unused)' -A9) && { echo BUILD FAILED; exit 1; }; fi
cp $D $T/derust && D=$T/derust # a build meanwhile does no harm
(cd core && cargo test 2>&1) > $T/unit || { grep -E '^error|panicked|FAILED' -A5 $T/unit | head -20; touch $T/bad; }; echo "unit tests: $(sed -n 's/^test result: //p' $T/unit)"
tests/asserts.sh --build || exit 1 # before the limit on CPU time
# need WHAT AT-LEAST LIST.. : is the list complete?
need() { [ $(($# - 2)) -ge $2 ] || { echo "$1: only $(($# - 2)) tests, there were $2"; touch $T/bad; }; }
all=(tests/run*/*.rs tests/spec_{closures,drop,macros,traits}/*.rs tests/run_files/* tests/panic/*.rs tests/core/*.rs target/bench/{k10,k100}.rs); wasm=(); for f in "${all[@]}"; do case $f in tests/run_libc/*|tests/run_linux/*|tests/run_freebsd/*|tests/panic/08_mul_usize.rs) ;; # libc; rejected with 32-bit usize
  *) wasm+=("$f");; esac; done
here=(); for f in "${all[@]}"; do case $host$f in *darwin*tests/run_linux/*|*tests/run_freebsd/*) ;; *) here+=("$f");; esac; done
big=(target/bench/{r100,r100cd,r100m,m1}.rs); bad=(tests/reject*/*.rs tests/reject_files/*); cuts=(tests/*_{chunks,privacy,lex}/*.rs tests/{run,reject}_files/* tests/run_macros/*.rs tests/run_cfg/*.rs tests/run/*.rs tests/core/*.rs)
for f in "${all[@]}" "${big[@]}" "${bad[@]}" "${cuts[@]}"; do [ -s $f ] || { echo "MISSING $f (for target/bench see bench/inputs/README.md)"; touch $T/bad; }; done
# Every directory of tests must be in a list above or be named here, as what has a line of its own below (tests/upstream: tools/upstream.py; tests/realstd: tools/realtests.sh).
own=" $(echo spec_{files,privacy,cfg}{,_err} spec_{closures,drop,macros,traits}_err) crates crates_err procmac cargo harness unwind realstd upstream "
for d in tests/*/; do d=${d%/}; [[ $own = *" ${d#tests/} "* ]] || printf '%s\n' "${all[@]}" "${bad[@]}" | grep -q "^$d/" || { echo "$d is run by nobody"; touch $T/bad; }; done
need rejects 0 "${bad[@]}"; need tests 1181 "${here[@]}"; need wasm 1164 "${wasm[@]}"; need cuts 0 "${cuts[@]}"
# One after the other, each on several cores: at most $JOBS programs at once, none with more than 20 s of CPU time (HANDOVER, "Keeping the machine alive").
export JOBS=${JOBS:-4}; ulimit -t 20
tests/target.sh $D $host "${here[@]}" || touch $T/bad
tests/target.sh $D wasm32-wasip1 "${wasm[@]}" || touch $T/bad
for f in "" " -O" " -O -C debug-assertions=on"; do tests/messages.sh "$D$f" || touch $T/bad; tests/messages.sh "$D$f" wasm32-wasip1 wasmtime || touch $T/bad; done
# Panics that end the program at once.
FLAGS="-C panic=abort" tests/target.sh $D $host tests/panic/*.rs tests/run_{drop,closures,async}/*.rs || touch $T/bad
# Without any optimisation, and with all of them.
for f in "-C opt=-all" -O "-O -C debug-assertions=on"; do echo "with $f:"; FLAGS=$f tests/target.sh $D $host "${here[@]}" || touch $T/bad; FLAGS=$f tests/target.sh $D wasm32-wasip1 "${wasm[@]}" || touch $T/bad; done
for t in $($D --print target-list); do python3 tools/hashes.py $D -t $t "${all[@]}" "${big[@]}" >> $T/h || touch $T/bad; python3 tools/hashes.py $D -j 1,2,8 -t $t -O "${all[@]}" "${big[@]}" >> $T/h || touch $T/bad; done; cat $T/h # one by one: all would pass the limit of 20 s
tests/chunks.sh $D "${cuts[@]}" > $T/c; grep -v '^ok' $T/c; n=$(grep -c '^ok' $T/c); echo "cut in other places: $n ok"; [ $n = ${#cuts[@]} ] || touch $T/bad
tests/reject.sh $D "${bad[@]}" > $T/r; grep -v '^ok' $T/r; n=$(grep -c '^ok' $T/r); echo "rejected: $n ok"; [ $n = ${#bad[@]} ] || touch $T/bad
BUILT=1 tests/asserts.sh "${here[@]}" "${bad[@]}" tests/spec_{cfg,privacy}/*.rs > $T/a || { head -20 $T/a; touch $T/bad; }; tail -1 $T/a
BUILT=1 FLAGS=-O tests/asserts.sh "${here[@]}" > $T/a || { head -20 $T/a; touch $T/bad; }; tail -1 $T/a
for t in tests/spec_{closures,drop,macros,traits}_err; do bash $t/check.sh $D > $T/s || { head -20 $T/s; touch $T/bad; }; tail -1 $T/s; done
for t in tests/spec_{files,privacy,cfg}{,_err}; do bash $t/check.sh -j $JOBS $D > $T/s || { head -20 $T/s; touch $T/bad; }; tail -1 $T/s; done
tools/routines.sh $D --check || touch $T/bad
# Long lists of trait items and impls are looked up in another way (crowd.rs): all lists so, and none.
for f in tests/run_{traits,surface,closures}/*.rs; do for l in 0 4000000000; do $D "$f" -o $T/l$l -Z crowd-items=$l -Z crowd-impls=$l || touch $T/bad; done; cmp $T/l0 $T/l4000000000 || touch $T/bad; done
NO_ORACLE=1 tests/reject.sh "$D -Z crowd-items=0 -Z crowd-impls=0" tests/reject/crowd_*.rs > $T/r; ! grep -v '^ok' $T/r || touch $T/bad
# The same bytes with the code of the library that is in its image and without.
for f in "--target $host" "--target $host -O" "--target wasm32-wasip1 -O" "--target aarch64-apple-darwin -O" "--target $host -O -C panic=abort" "--target $host --test" "--target $host --no-panic-messages" "--target $host -C overflow-checks=off" "--target wasm32-wasip1" "--target aarch64-apple-darwin -C panic=abort"; do echo "precompiled, $f: $(tools/precompiled.py -j $JOBS $D "${all[@]}" -- $f > $T/s || { head -12 $T/s; touch $T/bad; }; tail -1 $T/s)"; done
# Programs of several crates; every test once more as a library with a program on top; damaged libraries.
for t in $host wasm32-wasip1; do
  python3 tests/crates.py tests/crates -j $JOBS --target $t $D > $T/s && python3 tests/crates.py tests/crates_err -j $JOBS --target $t $D >> $T/s && if [ $t = $host ]; then python3 tools/split.py $D -j $JOBS "${here[@]}" tests/spec_{cfg,privacy}/*.rs tests/spec_files/*/; else python3 tools/split.py $D --target $t -j $JOBS "${wasm[@]}"; fi >> $T/s || touch $T/bad; tail -5 $T/s | cut -c1-400; done
for t in aarch64-apple-darwin x86_64-unknown-linux-gnu wasm32-wasip1 x86_64-unknown-freebsd; do python3 tests/crates.py tests/crates -j $JOBS --target $t --hash $D | grep '^hash' | tee -a $T/h || touch $T/bad; done
grep '"<core>"' core/src/main.rs | grep -o 'lib/[a-z]*\.rs' | while read f; do case $f in lib/pers.rs) echo '#[cfg(panic = "unwind")] mod pers_ { use crate::unwind_::imp::*;'; cat core/src/$f; echo '}';; *) cat core/src/$f;; esac; done > $T/core.rs; for t in $($D --print target-list); do $D --target $t --edition 2024 --crate-type lib --crate-name core $T/core.rs -o $T/core.img || touch $T/bad; done # all of it, not only what a program uses
src=${RUST_SRC:-$(cd -P target/bench/.. && pwd)/rust-src} # the source of the real library, if it is there
real_args=; [ ! -d "$src/library" ] || real_args="--rust-src $src"
REAL_ARGS=$real_args python3 tests/procmac.py $D || touch $T/bad; python3 tools/pmfuzz.py $D -n 150 -j $JOBS > $T/s || { head -12 $T/s; touch $T/bad; }; tail -1 $T/s # macros that are programs of their own
{ tests/unwind.sh $D && tests/unwind.sh "$D -O" && tests/unwind.sh "$D -O -C debug-assertions=on"; } || touch $T/bad
# Real crates, if their sources are here: in the registry of cargo
python3 tools/realcrates.py $D -j $JOBS $real_args || touch $T/bad
tests/races.sh $D || touch $T/bad
tests/broken_pipe.sh $D || touch $T/bad
tests/before_main.sh $D || touch $T/bad
# The real core, alloc and std. From RUST_SRC, or rust-src next to target/bench, or the rustc at hand; with another version of it there these tests are left out.
src=${RUST_SRC:-$(cd -P target/bench/.. && pwd)/rust-src}; R="--std real"; [ ! -d "$src/library" ] || R+=" --rust-src $src"; echo 'fn main() {}' > $T/e.rs
if $D $R $T/e.rs -o $T/e 2> $T/s; then for x in tools/realtests.sh tests/unwind.sh tests/messages.sh; do FLAGS=$R $x $D || touch $T/bad; done; O="-O -C debug-assertions=off"; FLAGS="$R $O" tools/realtests.sh $D || touch $T/bad; for o in "" "$O"; do python3 tools/precompiled.py -j $JOBS $D tests/realstd/*.rs -- $R $o || touch $T/bad; done; tests/std_images.sh $D ${R#--std real} || touch $T/bad; python3 tests/layout.py $D $R || touch $T/bad; python3 tests/large_frames.py $D $R || touch $T/bad; FLAGS=$R tests/realstd/wasm.sh $D || touch $T/bad; for o in "" " $O"; do FLAGS=$R$o tests/target.sh $D wasm32-wasip1 $(ls tests/realstd/*.rs | grep -v 'unwind\|poison\|weak_math') tests/core/*.rs || touch $T/bad; done; for t in aarch64-apple-darwin x86_64-unknown-linux-gnu; do $D $R --target $t $T/e.rs -o $T/e || touch $T/bad; done
elif grep -q "needs the source" $T/s; then echo "tests/realstd: not run: $(tail -1 $T/s)"; else cat $T/s; touch $T/bad; fi
tests/reproducible.sh $D tests/core/*.rs tests/run_surface/*.rs || touch $T/bad; tests/volatile.sh $D || touch $T/bad; python3 tests/layout.py $D || touch $T/bad; tests/wasm_exports.sh $D || touch $T/bad; tests/link.sh $D || touch $T/bad; python3 tests/damage.py $D 200 || touch $T/bad; bash tests/cargo.sh $D || touch $T/bad; tests/harness/run.sh $D || touch $T/bad; tests/harness/run.sh $D wasm32-wasip1 wasmtime || touch $T/bad
tools/cutfile.py target/bench/r100.rs $T/tree > /dev/null
# Without messages, which name the files.
n=$( (perl -e 'alarm 10; exec @ARGV' $D --no-panic-messages target/bench/r100.rs -o $T/whole -j 1; shasum < $T/whole; for j in 1 2 8; do for k in 999999999 5000; do rm -f $T/cut; CHUNK=$k perl -e 'alarm 10; exec @ARGV' $D --no-panic-messages $T/tree/main.rs -o $T/cut -j $j; shasum < $T/cut; done; done) | sort -u | wc -l)
echo "r100 as a tree of files: $((n)) distinct outputs (want 1)"; [ $((n)) = 1 ] || touch $T/bad
[ -z "$SLOT_PID" ] || kill -USR1 $SLOT_PID # this machine is done: its place is free for others while we wait for the other one
wait
if [ "$leaf" ]; then sed 's/^/leaf: /' $T/leaf; grep -q '^exit 0' $T/leaf || touch $T/bad; [ $(grep -c '^hash' $T/h) = 14 ] && cmp <(grep '^hash' $T/h) <(grep '^hash' $T/leaf) && echo "same hashes on both hosts" || { echo "HASHES DIFFER between the hosts"; touch $T/bad; }; fi
[ -e $T/bad ]; r=$?; rm -rf $T; [ $r = 1 ] && echo "all checks passed" || { echo "CHECK FAILED"; exit 1; }
