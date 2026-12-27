#!/bin/bash
# tools/fuzzall.sh [--quick] [--arm64] [-t MINUTES] [-j JOBS] [--only WORD,..] [COMMIT] : every fuzzer in every mode, always with new seeds, on the machine of tools/host.sh: 10 minutes on 5 cores if nothing else is said.
# Prints what each mode compared, which are weak (most of their programs are invalid) and which did not run; exits with 1 if there were differences. Those are kept there in
# ~/src/derust/target/fuzzall/found/MODE-SEED-RUN: the command, its output and the programs. The time is that of the fuzzers alone; they go in rounds of 2 minutes, so that timings get their turn.
# --quick: 2 minutes on 8 cores, at least one portion of each mode: for every merge. A third of the programs is compiled with -O, of --unwind the first portion.
# Nearly all of it on x86-64, a tenth of each mode's time on wasm. --arm64: on this Mac instead, without wasm, 5 minutes on 4 cores, in target/fuzzall of the main checkout.
set -e; cd "$(dirname "$0")/.."; . tools/host.sh
min= jobs= only= c=HEAD arm=
while [ $# -gt 0 ]; do case $1 in --quick) min=2 jobs=8; shift;; --arm64) arm=1; shift;; -t) min=$2; shift 2;; -j) jobs=$2; shift 2;; --only) only=$2; shift 2;; -*) sed -n 2,7p "$0"; exit 2;; *) c=$1; shift;; esac; done
sha=$(git rev-parse --short=12 "$c^{commit}"); tool=$(git rev-parse --short=12 HEAD); F=src/derust/target/fuzzall
if [ $arm ]; then
  D=$(cd "$(git rev-parse --git-common-dir)/.." && pwd)/target/fuzzall; mkdir -p "$D/bin" "$D/tmp"; run=$(date +%m%d-%H%M%S)-$sha-arm64; export PYTHONDONTWRITEBYTECODE=1 DERUST_STRICT=1 TMPDIR=$D/tmp DERUST_CACHE=$D/std
  for s in $sha $tool; do [ -e "$D/bin/$s/tools" ] || git archive --prefix="$s/" "$s" core tools tests | tar x -C "$D/bin"; done
  build() { [ -x "$1/target/release/$2" ] || (cd "$1" && cargo build --release --offline 2>&1 | grep -A9 '^error' || true); [ -x "$1/target/release/$2" ] || { echo "no $2"; exit 1; }; }
  cd "$D"; build bin/$sha/core derust; build bin/$tool/tools/gen minigen; build bin/$tool/tools/difftest difftest
  # The fuzzers limit the size of files, which is less than that of an image.
  bin/$sha/core/target/release/derust --make-std aarch64-apple-darwin
  f=(python3 bin/$tool/tools/fuzzall.py --cc bin/$sha/core/target/release/derust --dir . --run $run --commit $sha --native); [ -z "$only" ] || f+=(--only "$only")
  "${f[@]}" -t $((${min:-5} * 60)) -j ${jobs:-4} || true
  ls -dt bin/* | tail -n +4 | xargs rm -rf; "${f[@]}" --report; exit
fi
min=${min:-10} jobs=${jobs:-5}; put_locks
for s in $sha $tool; do ssh "$host" "mkdir -p ~/$F/bin; test -e ~/$F/bin/$s/tools" || git archive --prefix="$s/" "$s" core tools tests | ssh "$host" "tar x -C ~/$F/bin"; done
ssh "$host" "bash -s -- $sha $tool $min $jobs $(printf %q "$only")" <<'R'
set -e; D=~/src/derust; cd $D/target/fuzzall; sha=$1 tool=$2 min=$3 jobs=$4 only=$5; run=$(date +%m%d-%H%M%S)-$sha
# As long as this run holds these locks, no other one takes its compiler and tools away; the time of the last use is for those that do not know of the locks.
mkdir -p use; exec 7> use/$sha 8> use/$tool; flock -s 7; [ $sha = $tool ] || flock -s 8; touch bin/$sha bin/$tool; [ -e bin/$sha/tools ] && [ -e bin/$tool/tools ] || { echo "bin/$sha was just removed: start again"; exit 1; }
export CARGO_HOME=$D/target/cargo-home TMPDIR=$D/target/tmp PATH=$HOME/.cargo/bin:$PATH PYTHONDONTWRITEBYTECODE=1 DERUST_STRICT=1 DERUST_CACHE=$D/target/std
f() { python3 bin/$tool/tools/fuzzall.py --cc bin/$sha/core/target/release/derust --dir . --run $run --commit $sha --only "$only" "$@"; }
# The builds are part of the first round: one place in the queue is enough for both.
cat > $TMPDIR/$run.sh <<'S'
build() { [ -x "$1/target/release/$2" ] || (cd "$1"; cargo build --release --offline 2>&1 | grep -A9 '^error' || true); [ -x "$1/target/release/$2" ] || { echo "no $2"; exit 3; }; }
build bin/$sha/core derust; for x in gen:minigen difftest:difftest; do build bin/$tool/tools/${x%:*} ${x#*:}; done
# The fuzzers limit the size of files, which is less than that of an image.
bin/$sha/core/target/release/derust --make-std x86_64-unknown-linux-gnu wasm32-wasip1 || exit 3
exec systemd-run --user --scope -q -p MemoryMax=10G -p MemorySwapMax=0 -p OOMPolicy=continue python3 bin/$tool/tools/fuzzall.py --cc bin/$sha/core/target/release/derust --dir . --run $run --commit $sha --only "$only" -t $n -j $jobs
S
export sha tool run only n jobs; trap 'rm -f $TMPDIR/$run.sh' EXIT
left=$(python3 -c "print(int(float('$min') * 60))")
while [ $left -gt 0 ]; do
  n=$((left < 120 ? left : 120)); left=$((left - n)); r=0
  touch bin/$sha bin/$tool; LATER=1 CORES=$jobs $D/busy bash $TMPDIR/$run.sh || r=$?; [ $r != 3 ] || exit 1; [ $r = 0 ] || echo "a round ended with $r"
done
r=0; f --report || r=$?
exec 7>&- 8>&-; ls -dt bin/* | tail -n +7 | while read -r x; do (flock -n 9 || exit 0; rm -rf "$x" "use/${x#bin/}") 9> "use/${x#bin/}"; done # the last few commits stay
exit $r
R
