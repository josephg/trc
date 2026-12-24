#!/bin/bash
# embed.sh OUT : builds a compiler and then once more with the images of our own core (`--std own`) for all targets inside, as OUT. It is the same without, but then
# they are files next to the compiler, made when they are first needed.
set -e; R=$(cd "$(dirname "$0")/.." && pwd); [ $# = 1 ] || { sed -n 2,3p "$0"; exit 2; }
export DERUST_IMAGES=$(mktemp -d); trap 'rm -rf "$DERUST_IMAGES"' EXIT
(cd "$R/core" && cargo build --release -q 2> "$DERUST_IMAGES/log") || { cat "$DERUST_IMAGES/log"; exit 1; }
cc=$R/core/target/release/derust
for t in $($cc --print target-list); do cp "$($cc --std own --target $t --print core-image)" "$DERUST_IMAGES/$t.img"; done
(cd "$R/core" && cargo build --release -q --features embed --target-dir "$R/target/embed" 2> "$DERUST_IMAGES/log") || { cat "$DERUST_IMAGES/log"; exit 1; }
cp "$R/target/embed/release/derust" "$1"
