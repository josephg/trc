#!/bin/bash
# tools/realtests.sh COMPILER [FILES..] : programs with the real std (`$FLAGS`, none by default), those of tests/realstd and tests/core if no others are given, print what those of rustc print, and have the same bytes with `--no-precompiled`. For the host.
# Each line of tests/realstd/no_std.txt is a library with `#![no_std]`, which we take if rustc does.
. "$(dirname "$0")/rustversion.sh"
export RUSTC_BOOTSTRAP=1 # some of the tests need a feature
cd "$(dirname "$0")/.." || exit 2; [ $# -ge 1 ] || { sed -n 2p tools/realtests.sh; exit 2; }
export D=$(cd "$(dirname "$1")" && pwd)/$(basename "$1") T=$(mktemp -d) X=$FLAGS; . tests/oracle.sh; export A=$(checks $X); shift; trap 'rm -rf "$T"' EXIT; ulimit -t 20
[ $# != 0 ] || set -- tests/realstd/*.rs tests/core/*.rs
[[ " $* " != *" tests/realstd/"* ]] || {
    n=0 bad=; while read -r l; do
        n=$((n + 1)); { echo '#![no_std]'; echo "$l"; } > "$T/l.rs"; r=ok o=ok
        rustc --edition 2021 -A warnings --crate-type lib --emit metadata "$T/l.rs" -o "$T/l.r" 2> /dev/null || r=no; "$D" $X --edition 2021 --crate-type lib "$T/l.rs" -o "$T/l.d" 2> "$T/l.err" || o=no
        [ $r = $o ] || { bad=1; echo "FAIL no_std: rustc $r, ours $o $(head -1 "$T/l.err"): $l"; }
    done < tests/realstd/no_std.txt; echo "no_std: $n cases"
    # The methods of std are there for a program with `#![no_std]` if a library that it uses has std, also one that says `no_std` and `extern crate std`.
    { echo '#![no_std] extern crate std; pub fn f() {}'; } > "$T/l.rs"; echo '#![no_std] fn main() { l::f(); assert!(2.5f64.floor() == 2.0); }' > "$T/m.rs"
    "$D" $X --edition 2021 --crate-type lib --crate-name l "$T/l.rs" -o "$T/libl.rlib" && "$D" $X --edition 2021 "$T/m.rs" --extern l="$T/libl.rlib" -o "$T/m" && "$T/m" || { bad=1; echo "FAIL no_std: a library that uses std"; }
    # What reads symbols is in a program only if it has some. (wasm has none: then there is nothing to see.)
    echo 'fn main() {}' > "$T/s.rs"
    has_fn() { "$D" $X $2 --map "$T/s.rs" -o "$T/s" 2> /dev/null | grep -q "$1"; }
    # The first looks for names, the second makes them readable.
    for f in mapping_for_lib print_dyn_trait; do
        if has_fn $f "-C strip=symbols" || has_fn $f "" || ! has_fn $f "-g"; then bad=1; echo "FAIL symbols: $f in a program that has none, or not in one with -g"; fi
    done
    # Without messages for panics bodies of the library are read again.
    echo 'fn main() { let r = std::panic::catch_unwind(|| [1, 2][std::hint::black_box(2)]); println!("{:?} {}", vec![1.5], r.is_err()); }' > "$T/q.rs"
    for o in "" -O; do "$D" $X $o --no-panic-messages "$T/q.rs" -o "$T/q" 2> /dev/null && [ "$("$T/q" 2> /dev/null)" = "[1.5] true" ] || { bad=1; echo "FAIL --no-panic-messages $o"; }; done
    # The code of the library for wasm, with and without `-O`, at least once.
    command -v wasmtime > /dev/null || echo "NOT RUN: realtests for wasm: there is no wasmtime"
    ! command -v wasmtime > /dev/null || { echo 'fn main() { let v: Vec<String> = (0..3).map(|i| format!("{i}")).collect(); println!("{}", v.join(" ")); }' > "$T/w.rs"
    for o in "" -O; do "$D" $X $o --target wasm32-wasip1 "$T/w.rs" -o "$T/w" 2> /dev/null && [ "$(wasmtime "$T/w" 2>&1)" = "0 1 2" ] || { bad=1; echo "FAIL wasm $o"; }; done; }; }
one() {
    n=$T/$(echo "$1" | tr / _); p=; ! grep -q "catch_unwind\|spawn" "$1" || p="-C panic=unwind"
    e=$(sed -n "s|^// edition: ||p" "$1"); e=${e:-2021}
    f=$(sed -n '1s,^// flags: ,,p' "$1") # for both compilers
    RUSTC_BOOTSTRAP=1 rustc --edition $e $f -A warnings $A ${p:--C panic=abort} "$1" -o "$n.r" 2>/dev/null || { echo "FAIL $1: rustc rejects it"; return; }
    "$D" $X --edition $e $f ${p:--C panic=abort} "$1" -o "$n.d" 2> "$n.err" || { echo "FAIL $1: $(head -1 "$n.err")"; return; }
    "$D" $X --edition $e $f --no-precompiled ${p:--C panic=abort} "$1" -o "$n.p" 2>/dev/null
    # Lines within macros of the library only its image knows exactly.
    if [[ " $f " == *" -g "* ]]; then
        "$D" $X --edition $e $f -C strip=debuginfo ${p:--C panic=abort} "$1" -o "$n.d0" 2>/dev/null
        "$D" $X --edition $e $f -C strip=debuginfo --no-precompiled ${p:--C panic=abort} "$1" -o "$n.p0" 2>/dev/null
        cmp -s "$n.d0" "$n.p0"
    else cmp -s "$n.d" "$n.p" || { [ -s "$n.p" ] && grep -q "^// other bytes without images: " "$1"; }; fi || echo "FAIL $1: other bytes without the code of the images"
    for k in r d; do "$n.$k" > "$n.$k.out" 2>/dev/null; echo "exit $?" >> "$n.$k.out"; done
    if cmp -s "$n.r.out" "$n.d.out"; then echo ok; else echo "FAIL $1: another output"; fi; rm -f "$n".*
}
export -f one
printf '%s\n' "$@" | xargs -P "${JOBS:-4}" -I{} bash -c 'one {}' 2>/dev/null | sort | uniq -c | sort -rn > "$T/all"; cat "$T/all"
# A program that says nothing was killed, or the script had no room.
n=$(sed -n 's/^ *\([0-9]*\) ok$/\1/p' "$T/all"); [ "${n:-0}" = $# ] || echo "FAIL: ${n:-0} of $# programs are ok"
! grep -q FAIL "$T/all" && [ ! "$bad" ] && [ "${n:-0}" = $# ]
