#!/bin/bash
# tools/upstream_leaf.sh COMMIT [OPTIONS OF upstream.py] : builds COMMIT on the machine of tools/host.sh and runs tools/upstream.py there (of the working tree), 10 to 20 s for all of tests/ui.
#   tools/upstream_leaf.sh HEAD --shim --next        a baseline written with --update is copied back
# Everything is under ~/src/derust/target/upstream: rust/ (copy of the parts of ~/3rdparty/rust that are read), ext/ (gccrs, reference), bin/, tmp/.
set -e; cd "$(dirname "$0")/.."; . tools/host.sh; put_locks; sha=$(git rev-parse --short "$1^{commit}"); shift
U=src/derust/target/upstream; tool=tool-$sha-$$; ssh $host "mkdir -p ~/$U/rust ~/$U/bin ~/$U/tmp ~/$U/$tool" # a place for each run: branches have their own runner and baseline
(cd "${RUST_SRC:-$HOME/3rdparty/rust}" && rsync -a --relative tests/ui tests/crashes tests/auxiliary/rust_test_helpers.c tests/auxiliary/minisimd.rs tests/auxiliary/minicore.rs compiler/rustc_feature/src library/{core,alloc,std}/src/lib.rs src/tools/miri/tests/pass compiler/rustc_codegen_cranelift/example compiler/rustc_codegen_gcc/tests/run LICENSE-MIT LICENSE-APACHE COPYRIGHT "$host:$U/rust/")
rsync -a --relative ./tools/upstream* ./tests/upstream "$host:$U/$tool/"
ssh $host "test -x ~/$U/bin/derust-$sha" || git archive --prefix="src-${tool#tool-}/" "$sha" core | ssh $host "tar x -C ~/$U/bin"
info="$(git rev-parse "$sha" | cut -c1-12) $(git log -1 --format=%cI "$sha") $(git rev-parse --abbrev-ref HEAD)"
ssh $host "bash -s -- $sha $tool $(printf '%q ' "$info" "$@")" <<'R'
set -e; cd ~/src/derust/target/upstream; sha=$1 tool=$2; export UPSTREAM_COMMIT=$3 UPSTREAM_LOG=~/src/derust/upstream-runs.tsv; shift 3
export RUSTUP_AUTO_INSTALL=0 PYTHONDONTWRITEBYTECODE=1 CARGO_HOME=$PWD/../cargo-home TMPDIR=$PWD/tmp; cores=$HOME/src/derust/busy
src=bin/src-${tool#tool-} # of this run alone: two runs may build the same commit at once
if [ -d "$src" ]; then
  (cd "$src/core"; $cores cargo build --release --offline 2>&1 | tail -1)
  cp "$src/core/target/release/derust" "$src/finished"
  mv "$src/finished" bin/derust-$sha
  rm -r "${src:?}"
fi
$cores systemd-run --user --scope -q -p MemoryMax=20G -p MemorySwapMax=0 -p OOMPolicy=continue timeout 900 python3 $tool/tools/upstream.py --rust rust --tmp tmp/$tool --cc bin/derust-$sha "$@"
R
case " $* " in *" --update "*) rsync -a "$host:$U/$tool/tests/upstream/" tests/upstream/;; esac
ssh $host "rm -rf ~/$U/$tool ~/$U/tmp/$tool"
