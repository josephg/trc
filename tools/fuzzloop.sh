#!/bin/bash
# tools/fuzzloop.sh [COMMIT] | --status | --stop : fuzzes COMMIT (main) on the machine for tests without end, on the cores that nobody uses. At each landing it is called again and the loop goes
# on with the new commit within two minutes. It takes no place in the queue of `busy`: it looks every 90 seconds how many cores were idle and takes most of those, at most 16, none if fewer than 3
# are; so what waits for a time limit is not starved, which plain `nice` does not give (each login has the same share there). Not below 16 GB of free memory or 40 GB of disk.
# --status: what was compared for each commit, and the differences; those are in ~/src/derust/target/fuzzall/found, as those of tools/fuzzall.sh.
set -e; cd "$(dirname "$0")/.."; . tools/host.sh; F=src/derust/target/fuzzall
case $1 in
--status) exec ssh "$host" "cd ~/$F && { cat loop.now 2>/dev/null; tail -n 12 loop.log; }";;
--stop) exec ssh "$host" "cd ~/$F && : > loop.stop && echo 'stops within two minutes'";;
esac
sha=$(git rev-parse --short=12 "${1:-main}^{commit}")
ssh "$host" "mkdir -p ~/$F/bin; test -e ~/$F/bin/$sha/tools" || git archive --prefix="$sha/" "$sha" core tools tests | ssh "$host" "tar x -C ~/$F/bin"
ssh "$host" "cd ~/$F || exit 1; cat > loop.new && mv loop.new loop.sh; echo $sha > loop.want.new && mv loop.want.new loop.want; rm -f loop.stop; if flock -n loop.lock true; then setsid nohup bash loop.sh > loop.out 2>&1 < /dev/null 7>&- & sleep 1; echo 'started: $sha'; else echo 'goes on with $sha'; fi" <<'R'
# Made by tools/fuzzloop.sh, runs in target/fuzzall. A new text of it counts from the next start on.
D=~/src/derust; cd $D/target/fuzzall || exit 1; exec 9> loop.lock; flock -n 9 || exit 0; mkdir -p use
export CARGO_HOME=$D/target/cargo-home TMPDIR=$D/target/tmp PATH=$HOME/.cargo/bin:$PATH PYTHONDONTWRITEBYTECODE=1 DERUST_STRICT=1 DERUST_CACHE=$D/target/std
renice -n 19 $$ > /dev/null; prlimit --pid $$ --core=1:1; echo 0 > /proc/self/coredump_filter; have=
idle() { local a b; read -r _ a1 a2 a3 a4 a5 a6 a7 a8 _ < /proc/stat; sleep 10; read -r _ b1 b2 b3 b4 b5 b6 b7 b8 _ < /proc/stat
  a=$((b4 + b5 - a4 - a5)); b=$((b1 + b2 + b3 + b4 + b5 + b6 + b7 + b8 - a1 - a2 - a3 - a4 - a5 - a6 - a7 - a8)); echo $((a * $(nproc) / (b ? b : 1))); }
f() { python3 bin/$have/tools/fuzzall.py --cc bin/$have/core/target/release/derust --dir . --run loop-$have --commit $have "$@"; }
sums() { [ -z "$have" ] || echo "$(date '+%m-%d %H:%M') $have $(f --report 2>&1 | grep 'programs compared')"; }
build() { [ -x "$1/target/release/$2" ] || (cd "$1" && cargo build --release --offline 2>&1 | grep -A9 '^error'); [ -x "$1/target/release/$2" ]; }
while [ ! -e loop.stop ]; do
  want=$(cat loop.want)
  if [ "$want" != "$have" ]; then
    sums >> loop.log; have=$want; exec 8> use/$have; flock -s 8
    build bin/$have/core derust && build bin/$have/tools/gen minigen && build bin/$have/tools/difftest difftest && bin/$have/core/target/release/derust --make-std x86_64-unknown-linux-gnu wasm32-wasip1 || { echo "$(date '+%m-%d %H:%M') $have does not build" >> loop.log; have=; sleep 120; continue; }
  fi
  j=$(($(idle) * 3 / 4)); [ $j -le 16 ] || j=16
  if [ $j -lt 2 ] || [ $(awk '/^MemAvailable/ { print int($2 / 1048576) }' /proc/meminfo) -lt 16 ] || [ $(df --output=avail -BG . | tail -1 | tr -dc 0-9) -lt 40 ]; then echo "$(date '+%H:%M') $have waits: $j cores" > loop.now; sleep 20; continue; fi
  echo "$(date '+%H:%M') $have on $j cores" > loop.now; touch bin/$have
  systemd-run --user --scope -q -p MemoryMax=12G -p MemorySwapMax=0 -p OOMPolicy=continue python3 bin/$have/tools/fuzzall.py --cc bin/$have/core/target/release/derust --dir . --run loop-$have --commit $have -t 90 -j $j > loop.last 2>&1
  sums > loop.sum; [ ! -s loop.sum ] || cat loop.sum >> loop.now
done
sums >> loop.log; echo stopped > loop.now
R
