#!/bin/bash
# check.sh [--pgo] : build (with --pgo the profile-guided binary of tools/pgo.sh), then (in parallel) differential tests, large-output check and determinism across thread counts.
cd "$(dirname "$0")/.."; T=$(mktemp -d); D=$PWD/core/target/release/derust; ulimit -t 200
if [ "$1" = --pgo ]; then D=$PWD/target/pgo/core/derust-pgo; tools/pgo.sh || exit 1; else
(cd core && cargo build --release 2>&1 | grep -E '^error' -A9) && { echo BUILD FAILED; exit 1; }; fi
( tests/quick.sh $D target/bench/k10.rs tests/run/*.rs tests/panic/*.rs tests/run_macros/*.rs tests/run_chunks/*.rs tests/run_cfg/*.rs tests/run_privacy/*.rs tests/run_files/* > $T/q; grep -v '^ok' $T/q; echo "tests: $(grep -c '^ok' $T/q) ok, $(grep -cE '^(FAIL|ORACLE)' $T/q) bad" ; grep -q '^ok' $T/q && ! grep -qE '^(FAIL|ORACLE)' $T/q || touch $T/bad ) &
( tests/quick.sh $D target/bench/k100.rs | tail -4 ) &
( for f in k10 k100 m1 r100 r100m; do [ -s target/bench/$f.rs ] || { echo "$f: MISSING target/bench/$f.rs, see bench/inputs/README.md"; touch $T/bad; continue; }; n=$(for j in 1 1 2 3 8 8 8; do perl -e 'alarm 10; exec @ARGV' $D target/bench/$f.rs -o $T/$f -j $j || echo failed $j; shasum < $T/$f; done | sort -u | wc -l); echo "$f: $((n)) distinct outputs (want 1)"; [ $((n)) = 1 ] || touch $T/bad; done ) &
( tests/chunks.sh $D tests/*_chunks/*.rs tests/*_privacy/*.rs tests/*_files/* tests/run_macros/*.rs tests/run_cfg/*.rs tests/run/*.rs > $T/c; grep -v '^ok' $T/c; echo "cut in other places: $(grep -c '^ok' $T/c) ok"; grep -q '^ok' $T/c && ! grep -qv '^ok' $T/c || touch $T/bad ) &
( tests/reject.sh $D tests/reject_privacy/*.rs tests/reject_files/* > $T/r; grep -v '^ok' $T/r; echo "rejected: $(grep -c '^ok' $T/r) ok"; grep -q '^ok' $T/r && ! grep -qv '^ok' $T/r || touch $T/bad ) &
( for t in tests/spec_{files,privacy,cfg}{,_err}; do bash $t/check.sh -j 3 $D > $T/s || { cat $T/s; touch $T/bad; }; tail -1 $T/s; done ) &
( [ -s target/bench/r100.rs ] || exit; tools/cutfile.py target/bench/r100.rs $T/tree > /dev/null; n=$( (perl -e 'alarm 10; exec @ARGV' $D target/bench/r100.rs -o $T/whole -j 1; shasum < $T/whole; for j in 1 2 8; do for k in 999999999 5000; do CHUNK=$k perl -e 'alarm 10; exec @ARGV' $D $T/tree/main.rs -o $T/cut -j $j || echo failed; shasum < $T/cut; done; done) | sort -u | wc -l); echo "r100 as a tree of files: $((n)) distinct outputs (want 1)"; [ $((n)) = 1 ] || touch $T/bad ) &
wait; [ -e $T/bad ]; r=$?; rm -rf $T; [ $r = 1 ] && echo "all checks passed" || { echo "CHECK FAILED"; exit 1; }
