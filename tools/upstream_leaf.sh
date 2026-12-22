#!/bin/bash
# tools/upstream_leaf.sh COMMIT [OPTIONS OF upstream.py] : builds COMMIT on leaf and runs tools/upstream.py there (of the working tree), 10 to 20 s for all of tests/ui.
#   tools/upstream_leaf.sh HEAD --shim --next        a baseline written with --update is copied back
# Everything is under ~/src/derust/target/upstream: rust/ (copy of the parts of ~/3rdparty/rust that are read), ext/ (gccrs, reference), bin/, tmp/.
set -e; cd "$(dirname "$0")/.."; sha=$(git rev-parse --short "$1^{commit}"); shift
U=src/derust/target/upstream; tool=tool-$sha-$$; ssh leaf "mkdir -p ~/$U/rust ~/$U/bin ~/$U/tmp ~/$U/$tool" # a place for each run: branches have their own runner and baseline
(cd "${RUST_SRC:-$HOME/3rdparty/rust}" && rsync -a --relative tests/ui tests/crashes compiler/rustc_feature/src library/{core,alloc,std}/src/lib.rs src/tools/miri/tests/pass compiler/rustc_codegen_cranelift/example compiler/rustc_codegen_gcc/tests/run LICENSE-MIT LICENSE-APACHE COPYRIGHT "leaf:$U/rust/")
rsync -a --relative ./tools/upstream* ./tests/upstream "leaf:$U/$tool/"
ssh leaf "test -x ~/$U/bin/derust-$sha" || git archive --prefix="src-$sha/" "$sha" core | ssh leaf "tar x -C ~/$U/bin"
info="$(git rev-parse "$sha" | cut -c1-12) $(git log -1 --format=%cI "$sha") $(git rev-parse --abbrev-ref HEAD)"
ssh leaf "bash -s -- $sha $tool $(printf '%q ' "$info" "$@")" <<'R'
set -e; cd ~/src/derust/target/upstream; sha=$1 tool=$2; export UPSTREAM_COMMIT=$3 UPSTREAM_LOG=~/src/derust/upstream-runs.tsv; shift 3
export PYTHONDONTWRITEBYTECODE=1 CARGO_HOME=$PWD/../cargo-home TMPDIR=$PWD/tmp; cores="taskset -c 8-15,24-31"
if [ ! -x bin/derust-$sha ]; then
  exec 9>> ../build.lock; flock -w 1800 9 || { echo "upstream_leaf.sh: no result: waited 30 minutes for build.lock" >&2; exit 1; }; (cd bin/src-$sha/core; $cores cargo build --release --offline 2>&1 | tail -1); exec 9>&-
  cp bin/src-$sha/core/target/release/derust bin/derust-$sha; rm -r bin/src-$sha
fi
systemd-run --user --scope -q -p MemoryMax=24G -p MemorySwapMax=0 -p OOMPolicy=continue $cores timeout 900 python3 $tool/tools/upstream.py --rust rust --tmp tmp/$tool --cc bin/derust-$sha "$@"
R
case " $* " in *" --update "*) rsync -a "leaf:$U/$tool/tests/upstream/" tests/upstream/;; esac
ssh leaf "rm -rf ~/$U/$tool ~/$U/tmp/$tool"
