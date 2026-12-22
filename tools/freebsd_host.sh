#!/bin/bash
# REMOTE=HOST tools/freebsd_host.sh [push] [build] [test] [hashes] [time] [clean] : the compiler itself on a FreeBSD machine that has cargo, rustc, python3, perl, bash and rsync.
#   push: the files of HEAD to ~/src/derust there, which must be ours or not exist    build: cargo build --release    test: programs, rejects, crates, cargo, damaged libraries
#   hashes: the outputs for all targets with -j 2, and of a sample with -j 1 and 4, against the compiler here (core/target/release/derust)    time: a few runs of r100 and k100 at -j 1
#   clean: removes what the build and the tests left, but the compiler.    Without a step: push build test hashes clean.
# HOST may have other work to do, so: lowest priority, 2 jobs, no network, nothing outside of ~/src/derust (temporary files too), at most 2 GB there, no step with less than 20 GB
# of disk or 3 GB of memory to be had, a build that uses up the memory is stopped. It installs nothing. tools/freebsd.sh is about programs for FreeBSD that are made here.
[ "$REMOTE" ] || { sed -n 2,7p "$0"; exit 2; }
cd "$(dirname "$0")/.."; steps=("$@"); [ $# -gt 0 ] || steps=(push build test hashes clean); T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
read -r -d '' common <<'R'
set -u; cd ~/src/derust && [ -e .derust-mirror ] || { echo "no mirror of ours: push first"; exit 9; }
avail() { echo $(($(sysctl -n vm.stats.vm.v_free_count vm.stats.vm.v_inactive_count vm.stats.vm.v_laundry_count | paste -sd+ -) * 4 / 1024)); } 2>/dev/null
room() { local d m u; d=$(df -kP . | awk 'NR == 2 { print int($4 / 1048576) }') m=$(avail) u=$(du -sm . | cut -f1); echo "$1: $d GB of disk free, $m MB of memory to be had, $u MB here, load $(sysctl -n vm.loadavg)"; [ $d -ge 20 ] && [ $m -ge 3000 ] && [ $u -lt 2000 ] || { echo "not enough: stopped"; exit 9; }; }
mkdir -p target/tmp; export TMPDIR=$PWD/target/tmp CARGO_HOME=$PWD/target/cargo-home CARGO_NET_OFFLINE=true CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2 JOBS=2 D=$PWD/core/target/release/derust; ulimit -c 0 -f 2097152 2>/dev/null || ulimit -c 0
R
there() { ssh -o BatchMode=yes "$REMOTE" "nice -n 20 bash -c $(printf %q "$common"$'\n'"$1")"; }
lists='l=(); for f in tests/run*/*.rs tests/run_files/* tests/panic/*.rs tests/core/*.rs; do case $f in tests/run_linux/*|tests/run_macros/q3.rs) ;; *) l+=("$f");; esac; done; bad=(tests/reject*/*.rs tests/reject_files/*)'
sample='tests/run/*.rs tests/core/*.rs tests/run_libc/*.rs target/bench/k100.rs target/bench/r100.rs'
for s in "${steps[@]}"; do echo "== $s"; case $s in
push) mkdir "$T/src"; git archive HEAD | tar x -C "$T/src"
  ssh -o BatchMode=yes "$REMOTE" 'mkdir -p ~/src && cd ~/src && if [ -e derust ]; then [ -e derust/.derust-mirror ]; else mkdir derust && touch derust/.derust-mirror; fi' || { echo "~/src/derust is there and not a mirror of ours: stopped"; exit 1; }
  rsync -a --delete --exclude /target --exclude /core/target --exclude /.derust-mirror "$T/src/" "$REMOTE:src/derust/" && there 'touch core/src/main.rs; room push; mkdir -p target/bench; for f in k100 r100; do [ -s target/bench/$f.rs ] || xz -dc bench/inputs/$f.rs.xz > target/bench/$f.rs; done' || exit 1;;
build) there 'room build; (cd core && exec cargo build --release > ../target/build.log 2>&1) & p=$!
  while kill -0 $p 2>/dev/null; do sleep 2; m=$(avail); [ "$m" -ge 1500 ] || { echo "only $m MB of memory left: stopped"; pkill -P $p; kill $p; }; done
  wait $p; r=$?; tail -1 target/build.log; [ $r = 0 ] || { grep -A9 "^error" target/build.log | head -30; exit 1; }; room built; $D -vV' || exit 1;;
esac; done
