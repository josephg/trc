#!/bin/bash
# tests/realstd/wasm.sh COMPILER : programs with the real std for wasm32-unknown-unknown do what those of rustc do. Needs wasmtime, and rustc's library for that target.
. "$(dirname "$0")/../../tools/rustversion.sh"
export RUSTC_BOOTSTRAP=1 # some of the tests need a feature
cd "$(dirname "$0")/../.." || exit 2; D=$(cd "$(dirname "$1")" && pwd)/$(basename "$1") T=$(mktemp -d) t=wasm32-unknown-unknown bad= n=0; trap 'rm -rf "$T"' EXIT; ulimit -t 20
for f in tests/realstd/wasm/*.rs; do
    rustc --target $t --edition 2021 -A warnings -C debug-assertions=on "$f" -o "$T/r" 2> "$T/err" || { echo "rustc rejects $f: $(head -1 "$T/err")"; exit 1; }
    "$D" $FLAGS --target $t --edition 2021 "$f" -o "$T/d" 2> "$T/err" || { echo "FAIL $f: $(tail -2 "$T/err")"; exit 1; }
    # `main` has two arguments, and a trap ends with 134.
    for c in "main 0 0" $(sed -n 's/^#\[no_mangle\] pub extern "C" fn \([a-z_]*\)().*/\1/p' "$f") "panics 1" "panics 3"; do
        n=$((n + 1)); for k in r d; do wasmtime run --invoke ${c%% *} "$T/$k" $([[ $c = *" "* ]] && echo ${c#* }) > "$T/$k.o" 2> "$T/$k.e"; echo "exit $?" >> "$T/$k.o"; grep -o "wasm trap.*" "$T/$k.e" >> "$T/$k.o"; done
        cmp -s "$T/r.o" "$T/d.o" || { bad=1; echo "FAIL $f, $c: $(tr '\n' ' ' < "$T/r.o")| ours: $(tr '\n' ' ' < "$T/d.o")$(tail -2 "$T/d.e")"; }
    done
done
# Our libc for WASI against wasi-libc: tests/realstd/wasi, each with an empty folder `/d`, arguments, an environment and an input.
t=wasm32-wasip1 w=0; for f in tests/realstd/wasi/*.rs; do
    w=$((w + 1)); RUSTC_BOOTSTRAP=1 rustc --target $t --edition 2021 -A warnings -C panic=abort -C debug-assertions=on "$f" -o "$T/r" 2> "$T/err" || { echo "rustc rejects $f: $(head -1 "$T/err")"; exit 1; }
    "$D" $FLAGS --target $t --edition 2021 "$f" -o "$T/d" 2> "$T/err" || { echo "FAIL $f: $(tail -2 "$T/err")"; exit 1; }
    for k in r d; do mkdir -p "$T/$w.$k"; printf 'l1\nl2\nl3' | wasmtime run --dir "$T/$w.$k::/d" --env A=1 --env C=q "$T/$k" a 'b c' > "$T/$k.o" 2> "$T/$k.e"; echo "exit $?" >> "$T/$k.o"; cat "$T/$k.e" >> "$T/$k.o"; done
    cmp -s "$T/r.o" "$T/d.o" || { bad=1; echo "FAIL $f"; diff -a "$T/r.o" "$T/d.o" | head -${LINES_:-10} | cut -c1-300; }
done; echo "files with WASI: $w programs"
echo "wasm without WASI: $n calls"; [ ! "$bad" ]
