#!/bin/bash
# pgo.sh NAME FEATURES INPUT.. : trains a core build on INPUTs and builds target/ab-pgo-NAME (M1). The raw profiles are merged on leaf,
# because the Mac has no llvm-profdata that reads this rustc's format (rustup's llvm-tools component would provide one).
cd "$(dirname "$0")/../.."; R=$PWD; n=$1 f=$2; shift 2; D=$R/target/pgo-$n; L=src/derust/target/bn/pgo; rm -rf "$D"; mkdir -p "$D"
RUSTFLAGS="-Cprofile-generate=$D/raw" cargo build --release --features $f --manifest-path core/Cargo.toml --target-dir target/pgen-$f 2>&1 | grep -E "^error" -A9
for i in "$@"; do LLVM_PROFILE_FILE="$D/raw/%p.profraw" target/pgen-$f/release/derust "$i" -o "$D/o" -j 1 >/dev/null 2>&1; done
ssh leaf "rm -rf $L/$n; mkdir -p $L/$n"; tar cf - -C "$D/raw" . 2>/dev/null | ssh leaf "tar xf - -C $L/$n; ~/.rustup/toolchains/nightly-x86_64-unknown-linux-gnu/lib/rustlib/x86_64-unknown-linux-gnu/bin/llvm-profdata merge -o $L/$n.profdata $L/$n" && scp -q leaf:$L/$n.profdata "$D/p.profdata"
RUSTFLAGS="-Cprofile-use=$D/p.profdata" cargo build --release --features $f --manifest-path core/Cargo.toml --target-dir target/ab-pgo-$n 2>&1 | grep -E "^error" -A9; ls -la target/ab-pgo-$n/release/derust
