#!/bin/bash
# tools/leaf.sh [--plain|--both] [--skip PROGRAM,..] COMMIT[,COMMIT..] FILE.. [-- BENCH.PY OPTIONS] : build commits of core on the benchmark machine
# and time them there. Builds are profile-guided (tools/pgo.sh); --plain uses `cargo build --release`, --both compares the two.
#   tools/leaf.sh HEAD k100 m1 -- -n 20 -j 1,8        FILE is a name in target/bench without .rs; no FILE = build only
# Each commit is built once: plain in ~/src/derust/target/builds/<commit>, PGO in builds/<commit>-pgo-<recipe>[-<skipped>]. Every
# commit is trained on its own, but with the recipe of HEAD and with one set of programs: those that all the commits accept.
# A program that crashes or hangs a commit stops the build; leave it out for all of them with --skip. Everything that loads the machine runs under
# bench.lock; time by hand with `flock ~/src/derust/target/bench.lock ...` too. Uncommitted changes are not seen.
set -e; cd "$(dirname "$0")/.."
host=leaf; root=/home/seph/src/derust
kinds=pgo; skip=
while :; do case $1 in --plain) kinds=plain; shift;; --both) kinds="plain pgo"; shift;; --skip) skip=$2; shift 2;; *) break;; esac; done
[ $# -ge 1 ] && [ "${1#-}" = "$1" ] || { sed -n 2,9p "$0"; exit 2; }
shas=(); for c in ${1//,/ }; do shas+=("$(git rev-parse --verify "$c^{commit}")"); done; shift
files=(); while [ $# -gt 0 ] && [ "$1" != -- ]; do files+=("$1"); shift; done; [ "$1" != -- ] || shift
tool=$(git rev-parse HEAD) # bench.py and pgo.sh come from the current commit
git cat-file -e $tool:tools/pgo.sh
refs=($(printf '%s\n' "${shas[@]}" $tool | sort -u | sed 's|.*|&:refs/bench/&|'))
git push -q "ssh://$host$root" "${refs[@]}"
ssh $host "bash -s -- $(printf '%q ' "$root" "$skip" "$kinds" "$tool" "${#shas[@]}" "${shas[@]}" "${#files[@]}" "${files[@]}" "$@")" <<'R'
set -e; cd "$1"; skip=$2 kinds=$3 tool=$4; shift 4
shas=("${@:2:$1}"); shift $(($1 + 1)); files=("${@:2:$1}"); shift $(($1 + 1))
B=$PWD/target/builds; lock=$PWD/target/bench.lock
export CARGO_HOME=$PWD/target/cargo-home TMPDIR=$PWD/target/tmp; mkdir -p "$B" "$TMPDIR" "$CARGO_HOME"
cc=
for s in "${shas[@]}" $tool; do
  d=$B/${s:0:12}
  [ -d "$d" ] || { t=$(mktemp -d "$B/new.XXXXXX"); chmod 755 "$t"; git archive "$s" | tar x -C "$t"; mv -T "$t" "$d" || rm -rf "$t"; }
done
T=$B/${tool:0:12}/tools; recipe=$("$T/pgo.sh" --recipe-id) W=$B/work-pgo
if [ "$kinds" != plain ]; then # the programs that some commit rejects are left out for all
  mkdir -p "$W"; given=$skip
  for s in "${shas[@]}"; do
    w=$W/${s:0:12}-$recipe r=$W/${s:0:12}-$recipe-$(echo "$given" | cksum | cut -d' ' -f1).rejects
    [ -f "$r" ] || { "$T/pgo.sh" --probe --src "$B/${s:0:12}" --out "$w" --lock "$lock" ${given:+--skip "$given"}; cp "$w/rejects" "$r"; }
    skip=$skip,$(paste -sd, "$r")
  done
  skip=$(tr , '\n' <<< "$skip" | sed '/^$/d' | sort -u | paste -sd,)
  echo "training set for all commits: $("$T/pgo.sh" --list ${skip:+--skip "$skip"})${skip:+; without: $skip}"
  set=${skip:+-$(echo "$skip" | git hash-object --stdin | cut -c1-4)}
fi
for s in "${shas[@]}"; do for kind in $kinds; do
  d=$B/${s:0:12}
  if [ $kind = pgo ]; then
    x=$d-pgo-$recipe$set/derust-pgo w=$W/${s:0:12}-$recipe
    [ -x "$x" ] || { "$T/pgo.sh" --src "$d" --out "$w" --lock "$lock" ${skip:+--skip "$skip"}; mkdir -p "${x%/*}"; cp "$w/derust-pgo" "$x"; }
  else
    x=$d/core/target/release/derust
    [ -x "$x" ] || (cd "$d/core"; flock "$lock" cargo build --release --offline 2>&1 | grep -E '^error|Finished' -A9 || true)
  fi
  [ -x "$x" ] || { echo "$kind build of $s failed" >&2; exit 1; }
  echo "$kind build $x"; cc=$cc${cc:+,}$x
done; done
for f in "${files[@]}"; do flock "$lock" python3 "$T/bench.py" "$@" "$cc" "target/bench/$f.rs"; sleep 0.3; done # others get their turn in between
R
