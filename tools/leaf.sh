#!/bin/bash
# tools/leaf.sh COMMIT[,COMMIT..] FILE.. [-- BENCH.PY OPTIONS] : build commits of core on the benchmark machine and time them there.
#   tools/leaf.sh HEAD k100 m1 -- -n 20 -j 1,8        FILE is a name in target/bench without .rs; no FILE = build only
# Each commit is built once, in ~/src/derust/target/builds/<commit>. Everything that loads the machine runs under
# bench.lock; time by hand with `flock ~/src/derust/target/bench.lock ...` too. Uncommitted changes are not seen.
set -e; cd "$(dirname "$0")/.."
host=leaf; root=/home/seph/src/derust
[ $# -ge 1 ] || { sed -n 2,5p "$0"; exit 2; }
shas=(); for c in ${1//,/ }; do shas+=("$(git rev-parse --verify "$c^{commit}")"); done; shift
files=(); while [ $# -gt 0 ] && [ "$1" != -- ]; do files+=("$1"); shift; done; [ "$1" != -- ] || shift
tool=$(git rev-parse HEAD) # bench.py comes from the current commit
refs=($(printf '%s\n' "${shas[@]}" $tool | sort -u | sed 's|.*|&:refs/bench/&|'))
git push -q "ssh://$host$root" "${refs[@]}"
ssh $host "bash -s -- $(printf '%q ' "$root" "$tool" "${#shas[@]}" "${shas[@]}" "${#files[@]}" "${files[@]}" "$@")" <<'R'
set -e; cd "$1"; tool=$2; shift 2
shas=("${@:2:$1}"); shift $(($1 + 1)); files=("${@:2:$1}"); shift $(($1 + 1))
B=$PWD/target/builds; lock=$PWD/target/bench.lock
export CARGO_HOME=$PWD/target/cargo-home TMPDIR=$PWD/target/tmp; mkdir -p "$B" "$TMPDIR" "$CARGO_HOME"
cc=
for s in "${shas[@]}" $tool; do
  d=$B/${s:0:12}
  [ -d "$d" ] || { t=$(mktemp -d "$B/new.XXXXXX"); chmod 755 "$t"; git archive "$s" | tar x -C "$t"; mv -T "$t" "$d" || rm -rf "$t"; }
done
for s in "${shas[@]}"; do
  d=$B/${s:0:12}; x=$d/core/target/release/derust
  [ -x "$x" ] || (cd "$d/core"; flock "$lock" cargo build --release --offline 2>&1 | grep -E '^error|Finished' -A9 || true)
  [ -x "$x" ] || { echo "build of $s failed" >&2; exit 1; }
  echo "built $x"; cc=$cc${cc:+,}$x
done
[ ${#files[@]} = 0 ] || flock "$lock" python3 "$B/${tool:0:12}/tools/bench.py" "$@" "$cc" $(printf "target/bench/%s.rs " "${files[@]}")
R
