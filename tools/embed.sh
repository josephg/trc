#!/bin/bash
# embed.sh LIB.rs NAME OUT : builds a compiler, compiles LIB.rs with it as crate NAME for every target, and builds the compiler again with these images inside, as OUT.
# Crate NAME is then there for every program, unless `--image none` is given.
set -e; R=$(cd "$(dirname "$0")/.." && pwd); lib=$1 name=$2 out=$3; [ $# = 3 ] || { sed -n 2,3p "$0"; exit 2; }
export DERUST_IMAGES=$(mktemp -d); trap 'rm -rf "$DERUST_IMAGES"' EXIT
(cd "$R/core" && cargo build --release -q 2> "$DERUST_IMAGES/log") || { cat "$DERUST_IMAGES/log"; exit 1; }
cc=$R/core/target/release/derust
for t in $($cc --print target-list); do $cc --target $t --image none --crate-type lib --crate-name $name "$lib" -o "$DERUST_IMAGES/$t.img"; done
(cd "$R/core" && cargo build --release -q --features embed --target-dir "$R/target/embed" 2> "$DERUST_IMAGES/log") || { cat "$DERUST_IMAGES/log"; exit 1; }
cp "$R/target/embed/release/derust" "$out"
