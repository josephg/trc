#!/bin/bash
# tools/quick.sh [COMMIT] [FILTER] : what a branch must pass before it goes into a batch: builds COMMIT (default HEAD) on the machine of tools/host.sh and runs in one to three minutes a sample
# of the tests with every kind of target, library and optimisation, where the whole tools/check.sh has failed for branches that were tested in one of these ways only. All steps run at the same time.
# FILTER (a pattern of grep -E) picks steps by name. Every step that fails is named with the first lines of what it said and the command that runs it alone. Exit code 0: all passed.
# The sample: each STEP-th test (default 9), always the tests that COMMIT changed against main, always the tests with the real library.
set -e; cd "$(dirname "$0")/.." # of the tests that panic on purpose none runs with the real library: on wasm their last output is lost
if [ "$1" != --there ]; then . tools/host.sh; put_locks; sha=$(git rev-parse --short "${1:-HEAD}^{commit}"); dir=target/check/quick-$sha
  new=$(git diff --name-only --diff-filter=AM "$(git merge-base main "$sha")" "$sha" -- tests | grep -E '^tests/(run|core|panic|realstd|reject)[^/]*/[^/]*\.rs$' | head -80 | tr '\n' ' ') || true
  git archive "$sha" core tools tests | ssh "$host" "mkdir -p ~/src/derust/$dir && tar x -m -C ~/src/derust/$dir"; ssh "$host" "cat > ~/src/derust/$dir/tools/quick.sh; chmod +x ~/src/derust/$dir/tools/quick.sh" < tools/quick.sh # also for commits that are older than it
  ssh "$host" "cd ~/src/derust/$dir && export NEW='$new' STEP='${STEP:-9}' QUICK='${2:-.}' && ../../../busy timeout 900 tools/quick.sh --there"; r=$?; ssh "$host" "rm -r ~/src/derust/$dir"; exit $r
fi
set +e; r=$(cd ../../.. && pwd); [ -e target/bench ] || { mkdir -p target; ln -s "$r/target/bench" target/bench; }; export RUSTUP_AUTO_INSTALL=0 CARGO_HOME=$r/target/cargo-home TMPDIR=$r/target/tmp ORACLE=$r/target/oracle JOBS=4 BUILT=1; t0=$(date +%s)
T=$(mktemp -d); trap 'rm -r "$T"' EXIT; 
( flock 9; cd core && touch src/main.rs && CARGO_TARGET_DIR=$r/target/quick-build cargo build --release --offline > $T/build 2>&1; cp "$r/target/quick-build/release/derust" $T/derust 2>/dev/null ) 9> "$r/target/quick-build.lock"
if grep -qE '^(error|warning: unused)' $T/build; then grep -E '^(error|warning: unused)' -A7 $T/build | head -30; echo "BUILD FAILED"; exit 1; fi; echo "built in $(($(date +%s) - t0)) s"
export D=$T/derust T; src=$r/target/rust-src; R="--std real"; [ ! -d "$src/library" ] || R+=" --rust-src $src"; export R; ulimit -c 0
for o in "" -O "--target wasm32-wasip1" "--target wasm32-wasip1 -O"; do echo 'fn main() {}' > $T/e.rs; $D $R $o $T/e.rs -o $T/e > $T/img 2>&1 || { cat $T/img; echo "THE IMAGES OF THE REAL LIBRARY FAIL $o"; exit 1; }; done
pick() { ls "$@" 2>/dev/null | awk -v s="$STEP" 'NR % s == 1 % s'; }; new() { for f in $NEW; do case $f in $1) [ -s "$f" ] && echo "$f";; esac; done; }
both=$( { pick tests/run*/*.rs tests/core/*.rs tests/spec_{closures,drop,macros,traits}/*.rs; new 'tests/run*'; new 'tests/core/*'; } | grep -vE 'tests/run_(freebsd|linux|libc)/' | sort -u); std=$(ls tests/core/*.rs tests/run_drop/*.rs tests/run_closures/*.rs | grep -vxFf tests/panics.txt | awk 'NR % 4 == 1'); L=x86_64-unknown-linux-gnu; W=wasm32-wasip1
bad=$( { pick tests/reject*/*.rs; new 'tests/reject*'; } | sort -u)
names=(); step() { n=$1; shift; echo "$n" | grep -qE "$QUICK" || return; names+=("$n"); printf '%s\n' "$*" > "$T/$n.cmd"; ( s=$(date +%s); bash -c "$*" > "$T/$n.out" 2>&1; echo $? > "$T/$n.rc"; echo $(($(date +%s) - s)) > "$T/$n.s" ) & }
for o in "" "-O" "-O -C debug-assertions=on"; do k=${o//[^A-Za-z]/}; step "own-linux$k" "FLAGS='$o' tests/target.sh \$D $L" $both; step "own-wasm$k" "FLAGS='$o' tests/target.sh \$D $W" $both; done
for o in "" "-O"; do step "real-linux$o" "FLAGS=\"\$R $o\" tests/target.sh \$D $L" $std; step "real-wasm$o" "FLAGS=\"\$R $o\" tests/target.sh \$D $W" $std; step "realtests$o" "FLAGS=\"\$R $o ${o:+-C debug-assertions=off}\" tools/realtests.sh \$D"; done
step routines "tools/routines.sh \$D --check"; step reject "tests/reject.sh \$D" $bad "| grep -v '^ok' && exit 1; true"; step unwind "tests/unwind.sh \$D && tests/unwind.sh \"\$D -O\""; step messages "tests/messages.sh \$D && tests/messages.sh \"\$D -O\" $W wasmtime"
step core-as-crate "sed -n '/^grep .\"<core>\"/{s/ # all of it.*//;p;}' tools/check.sh > \$T/cc.sh; [ -s \$T/cc.sh ] && . \$T/cc.sh; [ ! -e \$T/bad ]"
step precompiled "for f in '--target $L' '--target $L -O' '--target $W -O' '--target aarch64-apple-darwin'; do tools/precompiled.py -j 4 \$D" $both "-- \$f || exit 1; done"
step hashes "for t in \$(\$D --print target-list); do python3 tools/hashes.py \$D -j 1,8 -t \$t -O" $both "|| exit 1; done"
step crates "python3 tests/crates.py tests/crates -j 4 \$D"; step chunks "tests/chunks.sh \$D" $(pick tests/*_{chunks,privacy,lex}/*.rs) "| grep -v '^ok' && exit 1; true"
wait; n=0; for x in "${names[@]}"; do if [ "$(cat "$T/$x.rc")" = 0 ]; then printf '%s %ss, ' "$x" "$(cat "$T/$x.s")"; else n=$((n + 1)); fi; done; echo
for x in "${names[@]}"; do [ "$(cat "$T/$x.rc")" = 0 ] || { echo "== FAILED: $x ($(cat "$T/$x.s") s)"; grep -vE '^ok|: ok$| ok, 0 bad' "$T/$x.out" | head -12 | cut -c1-260; echo "   alone: tools/quick.sh COMMIT '^$x\$'    runs: $(cut -c1-160 "$T/$x.cmd")"; }; done
echo "quick: $((${#names[@]} - n)) of ${#names[@]} steps passed in $(($(date +%s) - t0)) s"; [ $n = 0 ]
