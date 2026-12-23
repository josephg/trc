#!/bin/bash
# tools/fuzzall.sh [--arm64] [-t MINUTES] [-j JOBS] [--only WORD,..] [COMMIT] : every fuzzer in every mode, always with new seeds, on the machine of tools/host.sh: 10 minutes on 5 cores if nothing else is said.
# Prints what each mode compared, which are weak (most of their programs are invalid) and which did not run; exits with 1 if there were differences. Those are kept there in
# ~/src/derust/target/fuzzall/found/MODE-SEED-RUN: the command, its output and the programs. The time is that of the fuzzers alone; they go in rounds of 2 minutes, so that timings get their turn.
# Nearly all of it on x86-64, a tenth of each mode's time on wasm. --arm64: on this Mac instead, without wasm, 5 minutes on 4 cores, in target/fuzzall of the main checkout.
set -e; cd "$(dirname "$0")/.."; . tools/host.sh
min= jobs= only= c=HEAD arm=
while [ $# -gt 0 ]; do case $1 in --arm64) arm=1; shift;; -t) min=$2; shift 2;; -j) jobs=$2; shift 2;; --only) only=$2; shift 2;; -*) sed -n 2,6p "$0"; exit 2;; *) c=$1; shift;; esac; done
sha=$(git rev-parse --short=12 "$c^{commit}"); tool=$(git rev-parse --short=12 HEAD); F=src/derust/target/fuzzall
if [ $arm ]; then
  D=$(cd "$(git rev-parse --git-common-dir)/.." && pwd)/target/fuzzall; mkdir -p "$D/bin" "$D/tmp"; run=$(date +%m%d-%H%M%S)-$sha-arm64; export PYTHONDONTWRITEBYTECODE=1 TMPDIR=$D/tmp
  for s in $sha $tool; do [ -e "$D/bin/$s/tools" ] || git archive --prefix="$s/" "$s" core tools tests | tar x -C "$D/bin"; done
  build() { [ -x "$1/target/release/$2" ] || (cd "$1" && cargo build --release --offline 2>&1 | grep -A9 '^error' || true); [ -x "$1/target/release/$2" ] || { echo "no $2"; exit 1; }; }
  cd "$D"; build bin/$sha/core derust; build bin/$tool/tools/gen minigen; build bin/$tool/tools/difftest difftest
  f=(python3 bin/$tool/tools/fuzzall.py --cc bin/$sha/core/target/release/derust --dir . --run $run --commit $sha --native); [ -z "$only" ] || f+=(--only "$only")
  "${f[@]}" -t $((${min:-5} * 60)) -j ${jobs:-4} || true
  ls -dt bin/* | tail -n +4 | xargs rm -rf; "${f[@]}" --report; exit
fi
min=${min:-10} jobs=${jobs:-5}; put_locks
for s in $sha $tool; do ssh "$host" "mkdir -p ~/$F/bin; test -e ~/$F/bin/$s/tools" || git archive --prefix="$s/" "$s" core tools tests | ssh "$host" "tar x -C ~/$F/bin"; done
ssh "$host" "bash -s -- $sha $tool $min $jobs $(printf %q "$only")" <<'R'
set -e; D=~/src/derust; cd $D/target/fuzzall; sha=$1 tool=$2 min=$3 jobs=$4 only=$5; run=$(date +%m%d-%H%M%S)-$sha
export CARGO_HOME=$D/target/cargo-home TMPDIR=$D/target/tmp PATH=$HOME/.cargo/bin:$PATH PYTHONDONTWRITEBYTECODE=1
build() { (cd "$1"; $D/busy cargo build --release --offline 2>&1 | grep -A9 '^error' || true); [ -x "$1/target/release/$2" ] || { echo "no $2"; exit 1; }; }
[ -x bin/$sha/core/target/release/derust ] || build bin/$sha/core derust
for x in gen:minigen difftest:difftest; do [ -x bin/$tool/tools/${x%:*}/target/release/${x#*:} ] || build bin/$tool/tools/${x%:*} ${x#*:}; done
f="python3 bin/$tool/tools/fuzzall.py --cc bin/$sha/core/target/release/derust --dir . --run $run --commit $sha"; [ -z "$only" ] || f="$f --only $only"
left=$(python3 -c "print(int(float('$min') * 60))")
while [ $left -gt 0 ]; do
  n=$((left < 120 ? left : 120)); left=$((left - n))
  $D/busy systemd-run --user --scope -q -p MemoryMax=10G -p MemorySwapMax=0 -p OOMPolicy=continue $f -t $n -j $jobs || echo "a round ended with $?"
done
ls -dt bin/* | tail -n +7 | xargs -r rm -rf # the last few commits stay
$f --report
R
