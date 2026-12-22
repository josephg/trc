#!/bin/bash
# tests/target.sh COMPILER TARGET FILES.. : differential test for a target other than the host's, against rustc for the same target.
# Runs on a machine that can run the programs: wasm needs wasmtime. Expected results are kept in ORACLE (default target/oracle/TARGET).
# A test may be a directory with a main.rs. Fails unless every file is ok.
# WITH_BIN=DIR: do not compile, take DIR/<file with _ for /> (made on another machine).
ulimit -t 20; cc=$1 T=$2; shift 2; cd "$(dirname "$0")/.."; O=${ORACLE:-$PWD/target/oracle}/$T; W=$(mktemp -d); mkdir -p "$O"; export cc T O W
# abort() loses what stdout still holds (not on macOS); our programs end with exit(101), which does not. So the oracle runs without a
# buffer, or where that is not possible (wasm), its output need only be the beginning of ours if it panics.
run= ora=; case $T in wasm32-wasip1) run="wasmtime run" ora=$run;; *linux-gnu) ora="stdbuf -o0";; esac; export run ora V=$(rustc -V | cut -d' ' -f2)
limit() { perl -e 'alarm shift; exec @ARGV or exit 127' "$@"; }
one() { f=${1%/} k=${1//\//_} all=$1; [ -d "$1" ] && { all=$(find "$1" -type f | LC_ALL=C sort); f=$f/main.rs; }; h=$( (echo 2 $ora $V; cat $all) | git hash-object --stdin); e=$O/$k.$h
  if [ ! -s "$e" ]; then # oracle: 134 and 101 are both a panic
    RUSTC_BOOTSTRAP=1 limit 60 rustc --edition 2021 -A warnings -C debug-assertions=on -C overflow-checks=on -C panic=abort --target $T "$f" -o "$W/$k.rs" 2>"$W/$k.rerr" || { echo "ORACLE-REJECTS $f"; return; }
    limit 20 $ora "$W/$k.rs" > "$W/$k.exp" 2>/dev/null; r=$?; [ $r = 134 ] && r=101; echo "exit $r" >> "$W/$k.exp"; cp "$W/$k.exp" "$e.$$" && mv "$e.$$" "$e"; rm -f "$W/$k.rs"
  fi
  if [ -n "$WITH_BIN" ]; then b=$WITH_BIN/$k; [ -f "$b" ] || { echo "MISSING $f"; return; }
  else b=$W/$k.out; limit 10 "$cc" --target $T "$f" -o "$b" 2>"$W/$k.err" || { echo "COMPILE-FAIL $f: $(head -2 "$W/$k.err" | tr '\n' ' ')"; return; }; fi
  limit 20 $run "$b" > "$W/$k.got" 2>/dev/null; r=$?; [ $r = 134 ] && r=101; echo "exit $r" >> "$W/$k.got"
  # The part of the oracle's output that got out before a panic.
  if [ -n "$ora" ] && [ "$ora" = "$run" ] && [ $r = 101 ] && [ "$(tail -c 9 "$e")" = "exit 101" ]; then n=$(($(wc -c < "$e") - 9)); { [ $n = 0 ] || cmp -s <(head -c $n "$e") <(head -c $n "$W/$k.got"); } && { echo "ok $f"; rm -f "$b" "$W/$k".*; return; }; fi
  cmp -s "$e" "$W/$k.got" && echo "ok $f" || { echo "FAIL $f"; diff -a "$e" "$W/$k.got" | head -${LINES_:-4} | cut -c1-200; }; rm -f "$W/$k".*; }
export -f one limit
printf '%s\n' "$@" | xargs -P ${JOBS:-4} -I{} bash -c 'one {}' 2>/dev/null > "$W/log"; grep -v '^ok' "$W/log"; echo "$T: $(grep -c '^ok' "$W/log") ok, $(grep -cE '^(FAIL|ORACLE|MISS|COMPILE)' "$W/log") bad"; [ $# -ge 1 ] && [ $(grep -c '^ok' "$W/log") = $# ]; r=$?; rm -rf "$W"; exit $r
