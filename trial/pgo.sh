#!/bin/bash
# pgo.sh OUT: builds this tree with a profile, as rustc is built, into OUT/derust. The profile comes from crates that nobody measures, half of the
# runs with today's reader and half with the new core.
set -e; cd "$(dirname "$0")/.."; HERE=$PWD; OUT=$1; mkdir -p "$OUT"; T=$(mktemp -d); trap 'rm -rf "${T:?}"' EXIT
TOOL=$(find "$(rustc --print sysroot)" -name llvm-profdata | head -1); [ -n "$TOOL" ] || TOOL=$(command -v llvm-profdata) || { echo "no llvm-profdata"; ls "$(rustc --print sysroot)/lib/rustlib/x86_64-unknown-linux-gnu"; exit 1; }
"$TOOL" --version | head -2; rustc -vV | tail -2
cd core; RUSTFLAGS="-Cprofile-generate=$T/raw" CARGO_TARGET_DIR="$T/a" cargo build --release --offline 2>&1 | tail -1
cd "$HERE"; for core in "" 1; do export ${core:+DERUST_CORE=1}; DERUST="$T/a/release/derust" python3 trial/train.py memchr aho_corasick smallvec strsim unicode_ident foldhash anstyle bytes clap_lex num_conv powerfmt; done
unset DERUST_CORE; "$TOOL" merge -o "$T/all.profdata" "$T/raw"; ls -la "$T/all.profdata"
cd core; RUSTFLAGS="-Cprofile-use=$T/all.profdata" CARGO_TARGET_DIR="$T/b" cargo build --release --offline 2>&1 | tail -1
cp "$T/b/release/derust" "$OUT/derust.new"; mv "$OUT/derust.new" "$OUT/derust"; ls -la "$OUT/derust"
