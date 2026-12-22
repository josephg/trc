#!/bin/bash
# bv.sh SRC label "env settings" "extra rustflags" : builds a variant of SRC (dir holding core/) to bin/label
cd "$(dirname "$0")"; R=$PWD; src=$1; l=$2; shift 2
[ "$(uname)" = Linux ] && { export CARGO_HOME=$HOME/src/derust/target/cargo-home TMPDIR=$HOME/src/derust/target/tmp; nat="-Ctarget-cpu=native"; }
mkdir -p bin tgt; cd "$src/core"
env $1 RUSTFLAGS="$nat $2" CARGO_TARGET_DIR=$R/tgt/$l cargo build --release --offline 2>&1 | grep -E '^error' -A9 | head -20
cp $R/tgt/$l/release/derust $R/bin/$l && ls -l $R/bin/$l | awk '{printf "%s ",$5}' && echo $l
