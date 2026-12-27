#!/bin/bash
# tests/target.sh COMPILER TARGET FILES.. : differential test for a target other than the host's, against rustc for the same target.
# Runs on a machine that can run the programs: wasm needs wasmtime. Expected results are kept in ORACLE (default target/oracle/TARGET).
# A test may be a directory with a main.rs. Fails unless every file is ok.
# A first line `// flags: ..` has options for both compilers; FLAGS are options for ours alone, but `-C panic=..` counts for both, and rustc's program has the same checks (tests/oracle.sh).
# Without that both unwind where ours does by itself.
# WITH_BIN=DIR: do not compile, take DIR/<file with _ for /> (made on another machine).
# WITH_GOT=DIR: neither compile nor run, compare what is in DIR/<the same name>: output and `exit CODE` (tools/freebsd_host.sh).
# REMOTE=HOST: run the programs there by ssh (tests/remote.sh, which is careful with it); the only way for x86_64-unknown-freebsd. ORACLE_TARGET: the target
# whose results count, for FreeBSD that of this host, since rustc has no standard library for it here. Tests that ask for the target need one that is close.
. "$(dirname "$0")/../tools/rustversion.sh"
export RUSTC_BOOTSTRAP=1 # some of the tests need a feature
ulimit -t 20; cc=$1 T=$2; shift 2; cd "$(dirname "$0")/.."; W=$(mktemp -d); OT=${ORACLE_TARGET:-$T}
case $T in *freebsd) [ -n "$REMOTE$WITH_GOT" ] || { echo "$T: needs REMOTE=HOST"; exit 1; }; OT=${ORACLE_TARGET:-$(rustc -vV | sed -n 's/^host: //p')};; esac
O=${ORACLE:-$PWD/target/oracle}/$OT; mkdir -p "$O"; export cc T OT O W GOT=$WITH_GOT
# abort() loses what stdout still holds (not on macOS), and exit(101) does not. So all run with a buffer of one line, or where that is not possible (wasm), its output need only be the beginning of ours if it panics.
# Not without any buffer: tests/run/wide1.rs then writes 800,784 times one byte, 7 s on a busy disk; on 27 Dec 2026 it ended early, probably by the time limit.
how=unwind; case $T$FLAGS in *panic=abort*) how=;; *panic=unwind*) ;; wasm*) how=;; esac; export how
run= ora=; case $OT in wasm32-wasip1) run="wasmtime run" ora=$run;; *linux-gnu) ora="stdbuf -oL" run="stdbuf -oL";; esac; export run ora V=$(rustc -V | cut -d' ' -f2)
. tests/oracle.sh; export -f checks
flags() { [ -f "$1" ] && sed -n '1s,^// flags: ,,p' "$1"; }
# `// edition: 2024`
edition() { local e=$(sed -n "s|^// edition: ||p" "$1"); echo ${e:-2021}; }
# How a program ended with the code $1, if rustc's, whose output is $2, ended otherwise: the difference below shows only its first lines.
ended() { case $1 in 142) echo " (ended by the time limit)";; 152) echo " (ended by the limit of processor time)";; *) [ "$(tail -c 9 "$2" | grep -aoE 'exit [0-9]+$')" = "exit $1" ] || echo " (exit $1)";; esac; }
# What the processor has, for a program that asks for it: its result is another one on another machine.
asks() { [ -z "$ora" ] || [ "$ora" = "wasmtime run" ] || ! grep -qE "is_x86_feature_detected|cpuid" $1 || grep -m1 "^flags" /proc/cpuinfo | tr " " "\n" | grep -E "avx|sse|bmi|fma|sha|aes|gfni|vaes|adx" | sort | tr "\n" " "; }
limit() { perl -e 'alarm shift; exec @ARGV or exit 127' "$@"; }
one() { f=${1%/} k=${1//\//_} all=$1 fl=$(flags "$1"); [ -d "$1" ] && { all=$(find "$1" -type f | LC_ALL=C sort); f=$f/main.rs; }; on=$(checks $FLAGS $fl); h=$( (echo 3 $ora $V $how $on; asks "$all"; cat $all) | git hash-object --stdin); e=$O/$k.$h; case $f in tests/run_freebsd/*) e=$W/$k.said; sed -n 's|^//= ||p' "$f" > "$e";; esac
  if [ ! -s "$e" ]; then # oracle: 134 and 101 are both a panic
    RUSTC_BOOTSTRAP=1 limit 60 rustc --edition $(edition "$f") -A warnings -C panic=${how:-abort} ${fl//-O/} $on --target $OT "$f" -o "$W/$k.rs" 2>"$W/$k.rerr" || { echo "ORACLE-REJECTS $f"; return; }
    limit 20 $ora "$W/$k.rs" > "$W/$k.exp" 2>/dev/null; r=$?; [ $r = 134 ] && r=101
    case $r in 124|137|142|143|152) echo "ORACLE-HANGS $f ($r; not kept)"; return;; esac; echo "exit $r" >> "$W/$k.exp"; cp "$W/$k.exp" "$e.$$" && mv "$e.$$" "$e"; rm -f "$W/$k.rs"
  fi
  # A test that panics with rustc too shows nothing of what comes behind; one that means to is in tests/panic* or tests/unwind, or in the list.
  case $f in tests/panic*|tests/unwind/*) ;; tests/*) [ "$(tail -c 9 "$e")" != "exit 101" ] || grep -qxF "$f" tests/panics.txt || { echo "ORACLE-PANICS $f (if it is meant to: tests/panics.txt)"; return; };; esac
  if [ -n "$GOT" ]; then [ -f "$GOT/$k" ] || { echo "COMPILE-FAIL $f: $(head -2 "$W/bin.$k.err" 2>/dev/null | tr '\n' ' ')"; return; }; sed '$s/exit 134$/exit 101/' "$GOT/$k" > "$W/$k.said" && cat "$W/$k.said" > "$GOT/$k"; cmp -s "$e" "$GOT/$k" || { [ $k = tests_run_libc_21_libm.rs ] && close "$e" "$GOT/$k"; } && echo "ok $f" || { echo "FAIL $f"; diff -a "$e" "$GOT/$k" | head -${LINES_:-4} | cut -c1-200; }; return; fi
  if [ -n "$WITH_BIN" ]; then b=$WITH_BIN/$k; [ -f "$b" ] || { echo "MISSING $f"; return; }
  else b=$W/$k.out; limit 10 "$cc" --edition $(edition "$f") $FLAGS $fl --target $T "$f" -o "$b" 2>"$W/$k.err" || { echo "COMPILE-FAIL $f: $(head -2 "$W/$k.err" | tr '\n' ' ')"; return; }; fi
  limit 20 $run "$b" > "$W/$k.got" 2>/dev/null; r=$?; [ $r = 134 ] && r=101; echo "exit $r" >> "$W/$k.got"
  # The part of the oracle's output that got out before a panic.
  if [ -n "$ora" ] && [ "$ora" = "$run" ] && [ $r = 101 ] && [ "$(tail -c 9 "$e")" = "exit 101" ]; then n=$(($(wc -c < "$e") - 9)); { [ $n = 0 ] || cmp -s <(head -c $n "$e") <(head -c $n "$W/$k.got"); } && { echo "ok $f"; rm -f "$b" "$W/$k".*; return; }; fi
  cmp -s "$e" "$W/$k.got" && echo "ok $f" || { echo "FAIL $f$(ended $r "$e")"; diff -a "$e" "$W/$k.got" | head -${LINES_:-4} | cut -c1-200; }; rm -f "$W/$k".*; }
# The same but for the last digit: another libm.
close() { paste "$1" "$2" | perl -ne '($a, $b) = /^(\w{16})\t(\w{16})$/ or (($a, $b) = split /\t|\n/ and $a eq $b) ? next : exit 1; exit 1 if abs(hex($a) - hex($b)) > 2'; }
make() { f=${1%/} k=${1//\//_} fl=$(flags "$1"); [ -d "$1" ] && f=$f/main.rs; if [ -n "$WITH_BIN" ]; then cp "$WITH_BIN/$k" "$W/bin/"; else limit 10 "$cc" --edition $(edition "$f") $FLAGS $fl --target $T "$f" -o "$W/bin/$k" 2> "$W/bin.$k.err"; fi; }
export -f one asks limit ended make close flags edition
if [ -n "$REMOTE" ] && [ -z "$GOT" ]; then mkdir "$W/bin"; printf '%s\n' "$@" | xargs -P ${JOBS:-4} -I{} bash -c 'make {}'; tests/remote.sh "$REMOTE" "$W/bin" "$W/remote" || { rm -rf "$W"; exit 1; }; GOT=$W/remote; fi
printf '%s\n' "$@" | xargs -P ${JOBS:-4} -I{} bash -c 'one {}' 2>/dev/null > "$W/log"; grep -av '^ok' "$W/log"; echo "$T: $(grep -c '^ok' "$W/log") ok, $(grep -cE '^(FAIL|ORACLE|MISS|COMPILE)' "$W/log") bad"
# A test that says nothing was killed, or there was no room for what it says.
[ $(grep -cE '^(ok|FAIL|ORACLE|MISS|COMPILE)' "$W/log") -ge $# ] || { printf '%s\n' "$@" | grep -vxF -f <(sed -nE 's/^(ok|FAIL|ORACLE-[A-Z]*|MISSING|COMPILE-FAIL) ([^ :]*).*/\2/p' "$W/log") | sed 's/^/NO RESULT /' | head -5; df -h "$W" | tail -1; }
[ $# -ge 1 ] && [ $(grep -c '^ok' "$W/log") = $# ]; r=$?; rm -rf "$W"; exit $r
