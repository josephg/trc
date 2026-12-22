#!/bin/bash
# check.sh [--pgo] : build (with --pgo the profile-guided binary of tools/pgo.sh), then (in parallel) differential tests, large-output check and determinism across thread counts.
cd "$(dirname "$0")/.."; T=$(mktemp -d); D=$PWD/core/target/release/derust
if [ "$1" = --pgo ]; then D=$PWD/target/pgo/core/derust-pgo; tools/pgo.sh || exit 1; else
(cd core && cargo build --release 2>&1 | grep -E '^error' -A9) && { echo BUILD FAILED; exit 1; }; fi
( tests/quick.sh $D target/bench/k10.rs tests/run/*.rs tests/panic/*.rs > $T/q; grep -v '^ok' $T/q; echo "tests: $(grep -c '^ok' $T/q) ok, $(grep -cE '^(FAIL|ORACLE)' $T/q) bad" ) &
( tests/quick.sh $D target/bench/k100.rs | tail -4 ) &
( for f in k10 k100 m1; do n=$(for j in 1 1 2 3 8 8 8; do $D target/bench/$f.rs -o $T/$f -j $j || echo failed; shasum < $T/$f; done | sort -u | wc -l); echo "$f: $((n)) distinct outputs (want 1)"; done ) &
wait; rm -rf $T
