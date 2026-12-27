#!/bin/bash
# REMOTE=HOST tools/freebsd_host.sh [push] [build] [test] [hashes] [time] [clean] : the compiler itself on a FreeBSD machine that has cargo, rustc, python3, perl, bash and rsync.
#   push: the files of HEAD to ~/src/derust there, which must be ours or not exist    build: cargo build --release    test: programs, rejects, crates, cargo, damaged libraries
#   hashes: the outputs for all targets with -j 2, and of a sample with -j 1 and 4, against the compiler here (core/target/release/derust)    time: a few runs of r100 and k100 at -j 1
#   clean: removes what the build and the tests left, but the compiler.    Without a step: push build test hashes clean.
# HOST may have other work to do, so: lowest priority, 2 jobs, no network, nothing outside of ~/src/derust (temporary files too), at most 2 GB there, no step with less than 20 GB
# of disk or 3 GB of memory to be had, a build that uses up the memory is stopped. It installs nothing. tools/freebsd.sh is about programs for FreeBSD that are made here.
[ "$REMOTE" ] || { sed -n 2,7p "$0"; exit 2; }
cd "$(dirname "$0")/.."; steps=("$@"); [ $# -gt 0 ] || steps=(push build test hashes clean); r=0 T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
read -r -d '' common <<'R'
set -u; cd ~/src/derust && [ -e .derust-mirror ] || { echo "no mirror of ours: push first"; exit 9; }
avail() { echo $((($(sysctl -n vm.stats.vm.v_free_count vm.stats.vm.v_inactive_count vm.stats.vm.v_laundry_count | paste -sd+ -)) * 4 / 1024)); } 2>/dev/null
room() { local d m u; d=$(df -kP . | awk 'NR == 2 { print int($4 / 1048576) }') m=$(avail) u=$(du -sm . | cut -f1); echo "$1: $d GB of disk free, $m MB of memory to be had, $u MB here, load $(sysctl -n vm.loadavg)"; [ $d -ge 20 ] && [ $m -ge 3000 ] && [ $u -lt 2000 ] || { echo "not enough: stopped"; exit 9; }; }
mkdir -p target/tmp; export TMPDIR=$PWD/target/tmp CARGO_HOME=$PWD/target/cargo-home CARGO_NET_OFFLINE=true CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2 JOBS=2 DERUST_CACHE=$PWD/target/std D=$PWD/core/target/release/derust; ulimit -c 0
any() { printf '#!/bin/sh\nexec %s -C target-cpu=x86-64 "$@"\n' "$D" > target/tmp/derust && chmod +x target/tmp/derust && D=$PWD/target/tmp/derust; } # the machine may be older than x86-64-v3+, the default
current() { [ "$(cat .derust-mirror)" = "$HEAD" ] || { echo "the mirror is not HEAD: push and build first"; exit 9; }; } # tests of another commit may do what these rules do not allow
R
there() { ssh -o BatchMode=yes "$REMOTE" "HEAD=$(git rev-parse HEAD) nice -n 20 bash -c $(printf %q "$common"$'\n'"$1")"; }
lists='l=(); for f in tests/run*/*.rs tests/run_files/* tests/panic/*.rs tests/core/*.rs; do case $f in tests/run_linux/*|tests/run_macros/q3.rs) ;; *) l+=("$f");; esac; done; bad=(tests/reject*/*.rs tests/reject_files/*)'
for s in "${steps[@]}"; do echo "== $s"; case $s in
push) mkdir "$T/src"; git archive HEAD | tar x -C "$T/src"
  ssh -o BatchMode=yes "$REMOTE" 'mkdir -p ~/src && cd ~/src && if [ -e derust ]; then [ -e derust/.derust-mirror ]; else mkdir derust && touch derust/.derust-mirror; fi' || { echo "~/src/derust is there and not a mirror of ours: stopped"; exit 1; }
  rsync -a --delete --exclude /target --exclude /core/target --exclude /.derust-mirror "$T/src/" "$REMOTE:src/derust/" && there "echo $(git rev-parse HEAD) > .derust-mirror"'; touch core/src/main.rs; room push; mkdir -p target/bench; for f in k100 r100; do [ -s target/bench/$f.rs ] || xz -dc bench/inputs/$f.rs.xz > target/bench/$f.rs; done' || exit 1;;
build) there 'current; room build; (cd core && exec cargo build --release > ../target/build.log 2>&1) & p=$!
  while kill -0 $p 2>/dev/null; do sleep 2; m=$(avail); [ "$m" -ge 1500 ] || { echo "only $m MB of memory left: stopped"; pkill -P $p; kill $p; }; done
  wait $p; r=$?; tail -1 target/build.log; [ $r = 0 ] || { grep -A9 "^error" target/build.log | head -30; exit 1; }; room built; $D -vV' || exit 1;;
test) # Programs are made and run there; what they print is compared here with rustc's results, and what is said about rejected ones with what the compiler here says.
  there 'current 1>&2; room test 1>&2; any; '"$lists"'; W=$(mktemp -d); trap "rm -rf $W" EXIT; mkdir $W/out $W/run; export D W; ulimit -t 20
    one() { f=${1%/} k=${1//\//_}; [ -d "$1" ] && f=$f/main.rs; b=$W/$k.bin; if e=$("$D" "$f" -j $((RANDOM % 3 + 1)) -o $b 2>&1); then cd $W/run; ulimit -v 524288 -f 40960; { timeout -k 1 10 $b < /dev/null 2> /dev/null; echo $? > $b.code; } | head -c 1000000 > $W/out/$k; echo "exit $(cat $b.code)" >> $W/out/$k; else echo "NOT COMPILED $e" > $W/out/$k; fi; rm -f $b $b.code; }
    export -f one; printf "%s\n" "${l[@]}" | xargs -P 2 -I{} bash -c "one {}"; NO_ORACLE=1 LC_ALL=C bash tests/reject.sh $D "${bad[@]}" > $W/out/REJECTS 2>&1; tar czf - -C $W/out .' > "$T/got.tgz" || exit 1
  mkdir "$T/got"; tar xzf "$T/got.tgz" -C "$T/got"; eval "$lists"; M=$(cd "$(git rev-parse --git-common-dir)/.." && pwd)
  ORACLE=${ORACLE:-$M/target/oracle} REMOTE= WITH_GOT=$T/got tests/target.sh - x86_64-unknown-freebsd "${l[@]}" || r=1
  (ulimit -t 20; NO_ORACLE=1 LC_ALL=C tests/reject.sh core/target/release/derust "${bad[@]}") > "$T/rejects"; grep -v '^ok' "$T/got/REJECTS" | head; echo "rejected there: $(grep -c '^ok' "$T/got/REJECTS") of ${#bad[@]}"
  cmp "$T/rejects" "$T/got/REJECTS" && echo "the same messages as here" || { r=1; diff "$T/rejects" "$T/got/REJECTS" | head; }
  there 'set -o pipefail; any; ulimit -t 20; r=0; for x in crates crates_err; do python3 tests/crates.py tests/$x -j 2 $D | tail -5 || r=1; done; python3 tests/damage.py $D 200 || r=1; bash tests/cargo.sh $D || r=1; for t in tests/spec_{files,privacy,cfg}{,_err}; do bash $t/check.sh -j 2 $D > target/tmp/s || r=1; tail -1 target/tmp/s; done; exit $r' || r=1;;
hashes) c='ulimit -t 20; for t in $($D --print target-list); do python3 tools/hashes.py $D -j 1,2,4 -t $t tests/{run*,panic,core}/*.rs tests/run_files/* target/bench/{k100,r100}.rs; python3 tests/crates.py tests/crates -j 2 --target $t --hash $D | grep ^hash; done'
  there "current 1>&2; room hashes 1>&2; $c" > "$T/there"; (D=$PWD/core/target/release/derust JOBS=4 bash -c "$c") > "$T/here"; cat "$T/there"
  [ $(wc -l < "$T/there") = 10 ] && cmp "$T/here" "$T/there" && echo "the same bytes as from the compiler here" || { diff "$T/here" "$T/there"; r=1; };;
time) there 'room time; for f in r100f n100l; do for j in 1 4; do echo "$f -j $j"; python3 tools/bench.py -n 5 -j $j $D $(python3 -c "import sys; sys.path.insert(0, \"tools\"); import manyfiles; print(manyfiles.tree(\"$f\"))") | tail -1; done; done';;
clean) there 'mv core/target/release/derust target/derust && rm -rf core/target target/{tmp,std,cargo-home,embed,build.log} && mkdir -p core/target/release && mv target/derust core/target/release/; room left';;
*) sed -n 2,7p "$0"; exit 2;;
esac; done; exit $r
