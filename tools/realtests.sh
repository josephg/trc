#!/bin/bash
# tools/realtests.sh COMPILER IMAGES [FILES..] : programs with the real std that tools/realstd.sh has put into IMAGES, by default tests/realstd and tests/core, print what those of rustc print. For the host.
# Each line of tests/realstd/no_std.txt is a library with `#![no_std]`, which we take if rustc does.
cd "$(dirname "$0")/.." || exit 2; [ $# -ge 2 ] || { sed -n 2p tools/realtests.sh; exit 2; }
export D=$(cd "$(dirname "$1")" && pwd)/$(basename "$1") I=$(cd "$2" && pwd) T=$(mktemp -d); shift 2; trap 'rm -rf "$T"' EXIT; ulimit -t 20 -c 0
[ $# != 0 ] || set -- tests/realstd/*.rs tests/core/*.rs
[[ " $* " != *" tests/realstd/"* ]] || {
    n=0 bad=; while read -r l; do
        n=$((n + 1)); { echo '#![no_std]'; echo "$l"; } > "$T/l.rs"; r=ok o=ok
        rustc --edition 2021 -A warnings --crate-type lib --emit metadata "$T/l.rs" -o "$T/l.r" 2> /dev/null || r=no; "$D" --image "$I/std/libstd" --edition 2021 --crate-type lib "$T/l.rs" -o "$T/l.d" 2> "$T/l.err" || o=no
        [ $r = $o ] || { bad=1; echo "FAIL no_std: rustc $r, ours $o $(head -1 "$T/l.err"): $l"; }
    done < tests/realstd/no_std.txt; echo "no_std: $n cases"; }
X="--image $I/std/libstd --extern alloc=$I/alloc/liballoc"; for f in "$I"/dep/lib*; do X+=" --extern $(basename "$f" | cut -c4-)=$f"; done; export X
one() {
    n=$T/$(echo "$1" | tr / _); p=; ! grep -q "catch_unwind\|spawn" "$1" || p="-C panic=unwind"
    RUSTC_BOOTSTRAP=1 rustc --edition 2021 -A warnings -C debug-assertions=on ${p:--C panic=abort} "$1" -o "$n.r" 2>/dev/null || { echo "rustc rejects $1"; return; }
    "$D" $X --edition 2021 ${p:--C panic=abort} "$1" -o "$n.d" 2> "$n.err" || { echo "FAIL $1: $(head -1 "$n.err")"; return; }
    for k in r d; do "$n.$k" > "$n.$k.out" 2>/dev/null; echo "exit $?" >> "$n.$k.out"; done
    if cmp -s "$n.r.out" "$n.d.out"; then echo ok; else echo "FAIL $1: another output"; fi; rm -f "$n".*
}
export -f one
printf '%s\n' "$@" | xargs -P "${JOBS:-4}" -I{} bash -c 'one {}' 2>/dev/null | sort | uniq -c | sort -rn > "$T/all"; cat "$T/all"; ! grep -q FAIL "$T/all" && [ ! "$bad" ]
