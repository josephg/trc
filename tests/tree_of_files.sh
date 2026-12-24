#!/bin/bash
# tests/tree_of_files.sh COMPILER FILE : FILE cut into a tree of modules gives the same program, with any number of
# threads and any size of chunks. Without messages, which name the files.
export RUSTC_BOOTSTRAP=1 # some of the tests need a feature
cd "$(dirname "$0")/.." || exit 1
ulimit -t 20
cc=$1
d=$(mktemp -d)
trap 'rm -rf "$d"' EXIT

compile() { perl -e 'alarm 10; exec @ARGV' $cc --no-panic-messages "$@" || echo "FAIL $*"; }

tools/cutfile.py "$2" "$d/tree" > /dev/null || exit 1
compile "$2" -o "$d/whole" -j 1
for threads in 1 2 8; do
  for size in 999999999 5000; do
    CHUNK=$size compile "$d/tree/main.rs" -o "$d/cut" -j $threads
    cmp "$d/whole" "$d/cut" || { echo "FAIL: $threads threads, chunks of $size"; exit 1; }
    rm -f "$d/cut"
  done
done
echo "$2 as a tree of files: the same output"
