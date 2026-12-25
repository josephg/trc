#!/bin/bash
# tools/leaf.sh [--plain|--both] [--skip PROGRAM,..] COMMIT[,COMMIT..] FILE.. [-- BENCH.PY OPTIONS] : build commits of core on the
# benchmark machine and time them there. Builds are profile-guided (tools/pgo.sh); --plain uses `cargo build --release`, --both compares the two.
#   tools/leaf.sh HEAD k100 m1 -- -n 20 -j 1,8        FILE is a name in target/bench without .rs; no FILE = build only
# Each commit is built once: plain in ~/src/derust/target/builds/<commit>, PGO in builds/<commit>-pgo-<recipe>[-<skipped>]. Every
# commit is trained on its own, but with the recipe of HEAD and with one set of programs: what one commit rejects is left out for all,
# with a warning; a commit whose own recipe it is must reject nothing, or the build fails.
# A program that crashes or hangs a commit stops the build; leave it out for all of them with --skip. The machine is that of
# tools/host.sh: builds run as `busy`, timings as `quiet`, alone. Time by hand with `~/src/derust/quiet ...` too. Uncommitted changes are not seen.
set -e; cd "$(dirname "$0")/.."
. tools/host.sh; root=/home/seph/src/derust; put_locks
kinds=pgo; skip=
while :; do case $1 in --plain) kinds=plain; shift;; --both) kinds="plain pgo"; shift;; --skip) skip=$2; shift 2;; *) break;; esac; done
[ $# -ge 1 ] && [ "${1#-}" = "$1" ] || { sed -n 2,11p "$0"; exit 2; }
shas=(); for c in ${1//,/ }; do shas+=("$(git rev-parse --verify "$c^{commit}")"); done; shift
files=(); while [ $# -gt 0 ] && [ "$1" != -- ]; do files+=("$1"); shift; done; [ "$1" != -- ] || shift
tool=$(git rev-parse HEAD) # bench.py and pgo.sh come from the current commit
git cat-file -e $tool:tools/pgo.sh
refs=($(printf '%s\n' "${shas[@]}" $tool | sort -u | sed 's|.*|&:refs/bench/&|'))
git push -q "ssh://$host$root" "${refs[@]}"
ssh $host "bash -s -- $(printf '%q ' "$root" "$skip" "$kinds" "$tool" "${#shas[@]}" "${shas[@]}" "${#files[@]}" "${files[@]}" "$@")" <<'R'
set -e; cd "$1"; skip=$2 kinds=$3 tool=$4; shift 4
shas=("${@:2:$1}"); shift $(($1 + 1)); files=("${@:2:$1}"); shift $(($1 + 1))
B=$PWD/target/builds; t_build=0 t_bench=0 w_build=0 w_bench=0
export RUSTUP_AUTO_INSTALL=0 CARGO_HOME=$PWD/target/cargo-home TMPDIR=$PWD/target/tmp; mkdir -p "$B" "$TMPDIR" "$CARGO_HOME"
cc=
# under build|bench CMD.. : runs CMD with others (one at a time of these builds) or alone, as `busy` and `quiet` do, and accounts for waiting and working separately
under() { local n=$1 a b r=0; shift; a=${EPOCHREALTIME/./}; [ $n = bench ] || { exec 7>> target/build.lock; flock 7; }; exec 8>> target/gate.lock; flock 8; exec 9>> target/machine.lock
  if [ $n = bench ]; then flock 9; else flock -s 9; fi; exec 8>&-; b=${EPOCHREALTIME/./}; "$@" 9>&- 7>&- || r=$?; exec 9>&-; [ $n = bench ] || exec 7>&-
  eval "w_$n=\$((w_$n + b - a)) t_$n=\$((t_$n + ${EPOCHREALTIME/./} - b))"; return $r; }
for s in "${shas[@]}" $tool; do
  d=$B/${s:0:12}
  [ -d "$d" ] || { t=$(mktemp -d "$B/new.XXXXXX"); chmod 755 "$t"; git archive "$s" | tar x -C "$t"; mv -T "$t" "$d" || rm -rf "$t"; }
done
T=$B/${tool:0:12}/tools; recipe=$("$T/pgo.sh" --recipe-id) W=$B/work-pgo; mkdir -p "$W"
binary() { local d=$B/${2:0:12}; if [ $1 = pgo ]; then echo "$d-pgo-$recipe${skip:+-$(echo "$skip" | git hash-object --stdin | cut -c1-4)}/derust-pgo"; else echo "$d/core/target/release/derust"; fi; }
one() { local x w=$W/${2:0:12}-$recipe; x=$(binary $1 $2); [ ! -x "$x" ] || return 0
  if [ $1 = pgo ]; then "$T/pgo.sh" --src "$B/${2:0:12}" --out "$w" ${skip:+--skip "$skip"} > "$w.log" 2>&1 && mkdir -p "${x%/*}" && cp --sparse=never "$w/derust-pgo" "$x" && cmp "$w/derust-pgo" "$x"
  else (cd "$B/${2:0:12}/core"; cargo build --release --offline > "$W/${2:0:12}-plain.log" 2>&1); fi; }
builds() { local s k n=0; for s in "${shas[@]}"; do for k in $kinds; do one $k $s & n=$((n + 1)); [ $((n % 4)) != 0 ] || wait; done; done; wait; } # 4 at a time
missing() { local s k; for s in "${shas[@]}"; do for k in $kinds; do [ -x "$(binary $k $s)" ] || return 0; done; done; return 1; }
given=$skip
for try in 1 2; do # a second time if some commit turned out to reject a program
  skip=$( (tr , '\n' <<< "$given"; for s in "${shas[@]}"; do cat "$W/${s:0:12}-$recipe.rejects" 2>/dev/null || true; done) | sed '/^$/d' | sort -u | paste -sd,)
  for s in "${shas[@]}"; do # said aloud; and a commit that has this very recipe must accept all of it, or the recipe or the compiler is broken
    l=$(comm -23 <(sort -u "$W/${s:0:12}-$recipe.rejects" 2>/dev/null) <(tr , '\n' <<< "$given" | sort -u) | paste -sd,); [ -n "$l" ] || continue
    echo "leaf.sh: WARNING: ${s:0:12} rejects $l: NOT trained on, for any of the commits" >&2
    [ "$("$B/${s:0:12}/tools/pgo.sh" --recipe-id 2>/dev/null)" != "$recipe" ] || { grep 'is rejected' "$W/${s:0:12}-$recipe.log" >&2 || true; echo "leaf.sh: this is the training set of ${s:0:12} itself: fix the program or the compiler, or say --skip $l" >&2; exit 1; }
  done
  ! missing || under build builds
  again=; for s in "${shas[@]}"; do w=$W/${s:0:12}-$recipe; if [ -s "$w/rejects" ]; then mv "$w/rejects" "$w.rejects"; again=1; fi; done
  [ -n "$again" ] || break
done
for s in "${shas[@]}"; do for k in $kinds; do
  x=$(binary $k $s); [ -x "$x" ] || { l=$W/${s:0:12}-$recipe.log; [ $k = pgo ] || l=$W/${s:0:12}-plain.log; grep -E '^error' -A9 "$l" >&2 || tail -5 "$l" >&2; echo "$k build of $s failed" >&2; exit 1; }
  echo "$k build $x$([ $k = plain ] || grep seconds: "$W/${s:0:12}-$recipe.log" | sed 's/^/   /')"; cc=$cc${cc:+,}$x
done; done
[ "$kinds" = plain ] || echo "training set for all commits: $("$T/pgo.sh" --list ${skip:+--skip "$skip"} | cut -d: -f1) of recipe $recipe (tools/pgo.sh --list)${skip:+, without $skip}"
for f in "${files[@]}"; do under bench python3 "$T/bench.py" "$@" "$cc" "target/bench/$f.rs"; sleep 0.3; done # others get their turn in between
sec() { echo "$(($1 / 1000000)).$(($1 % 1000000 / 100000)) s"; }
echo "time: builds $(sec $t_build), timing $(sec $t_bench); waiting for build.lock $(sec $w_build), for the machine $(sec $w_bench)"
R
