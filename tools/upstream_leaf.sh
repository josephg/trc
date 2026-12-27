#!/bin/bash
# tools/upstream_leaf.sh COMMIT [OPTIONS OF upstream.py] : builds COMMIT on the machine of tools/host.sh and runs tools/upstream.py there (of the working tree), 10 to 20 s for all of tests/ui.
#   tools/upstream_leaf.sh HEAD --next        a baseline written with --update is copied back; RESULTS=FILE: everything, as JSON
# Everything is under ~/src/derust/target/upstream: rust-VERSION/ (from tools/rusttests.py), ext/ (gccrs, reference), bin/, tmp/.
set -e; cd "$(dirname "$0")/.."; . tools/host.sh; put_locks; sha=$(git rev-parse --short "$1^{commit}"); shift
U=src/derust/target/upstream; tool=tool-$sha-$$; ssh $host "mkdir -p ~/$U/bin ~/$U/tmp ~/$U/$tool" # a place for each run: branches have their own runner and baseline
tests=${RUST_TESTS:-$(python3 tools/rustversion.py)} # which version of rustc's tests: a tag or commit of its checkout
folder=$(python3 tools/rusttests.py "$tests")
rsync -a "$folder/" "$host:$U/rust-$tests/"
rsync -a --relative ./tools/*.py ./tools/upstream* ./tests/upstream "$host:$U/$tool/"
ssh $host "test -x ~/$U/bin/derust-$sha" || git archive --prefix="src-${tool#tool-}/" "$sha" core | ssh $host "tar x -C ~/$U/bin"
[ -z "$RESULTS" ] || set -- "$@" --json "tmp/$tool.json"
info="$(git rev-parse "$sha" | cut -c1-12) $(git log -1 --format=%cI "$sha") $(git rev-parse --abbrev-ref HEAD)"
ssh $host "bash -s -- $sha $tool $tests $(printf '%q ' "$info" "$@")" <<'R'
set -e; cd ~/src/derust/target/upstream; sha=$1 tool=$2 tests=$3; export UPSTREAM_COMMIT=$4 UPSTREAM_LOG=~/src/derust/upstream-runs.tsv; shift 4
! ls -d ~/.rustup/toolchains/$tests-* > /dev/null 2>&1 || export RUSTUP_TOOLCHAIN=$tests # for --rustc
export DERUST_BORROWCK=yes # tests/ui always counts it
export RUSTUP_AUTO_INSTALL=0 PYTHONDONTWRITEBYTECODE=1 CARGO_HOME=$PWD/../cargo-home TMPDIR=$PWD/tmp; cores=$HOME/src/derust/busy
src=bin/src-${tool#tool-} # of this run alone: two runs may build the same commit at once
if [ -d "$src" ]; then
  (cd "$src/core"; $cores cargo build --release --locked 2>&1 | tail -1)
  # Moved, not copied: on leaf's ZFS a copy made right after the build once had only zeros behind its first megabyte.
  mv "$src/core/target/release/derust" bin/derust-$sha
  rm -r "${src:?}"
fi
CORES=16 $cores systemd-run --user --scope -q -p MemoryMax=20G -p MemorySwapMax=0 -p OOMPolicy=continue timeout 900 python3 $tool/tools/upstream.py --rust rust-$tests --tmp tmp/$tool --cc bin/derust-$sha "$@"
R
if [ "$RESULTS" ]; then scp -q "$host:$U/tmp/$tool.json" "$RESULTS"; ssh $host "rm ~/$U/tmp/$tool.json"; fi
case " $* " in *" --update "*) rsync -a "$host:$U/$tool/tests/upstream/" tests/upstream/;; esac
ssh $host "rm -rf ~/$U/$tool ~/$U/tmp/$tool"
