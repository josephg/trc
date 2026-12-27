#!/bin/bash
# tests/races.sh DERUST [N]: compiles programs whose threads ask for the same things at the same moment N times (200) with -j 8. Every time the same bytes.
# The third has an allocator and tuple structs as fns, each needed by many fns at once: `G::fns` got two entries at one place, and `alloc` was `dealloc`.
# With `Konst.ty` taken back while it was read, 51 failed 67 times of 1,000 on 8 cores of leaf, 53 30 times; on the Mac never.
# The fourth stands on a library whose constants call fns with an `impl Trait`, whose bodies need other constants: one thread evaluated a constant and waited
# for a body, the one that read this body waited to evaluate a constant, for ever; 1 of 10 times on leaf. A hang is ended after 30 seconds.
export RUSTC_BOOTSTRAP=1 # some of the tests need a feature
D=$1; N=${2:-200}; T=$(mktemp -d); trap 'rm -rf "$T"' EXIT; cd "$(dirname "$0")/.." || exit 1; ulimit -t 20
{
    echo 'use std::alloc::{GlobalAlloc, Layout, System}; struct A; unsafe impl GlobalAlloc for A { unsafe fn alloc(&self, l: Layout) -> *mut u8 { System.alloc(l) } unsafe fn dealloc(&self, p: *mut u8, l: Layout) { System.dealloc(p, l) }'
    echo 'unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 { System.realloc(p, l, n) } unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 { System.alloc_zeroed(l) } }'
    echo '#[global_allocator] static G: A = A; use std::alloc::*;'
    for ((i = 0; i < 64; i++)); do
        l="let l = Layout::new::<[u32; $((i + 1))]>();"
        case $((i % 4)) in 0) b="$l let p = alloc(l); dealloc(p, l);";; 1) b="$l let p = alloc_zeroed(l); dealloc(p, l);";; 2) b="$l let p = realloc(alloc(l), l, 999); dealloc(p, Layout::from_size_align_unchecked(999, 4));";; 3) b="";; esac
        echo "struct S$i(u32); fn f$i(n: u32) -> u32 { unsafe { $b } Some(n).map(S$i).unwrap().0 }"
    done
    echo 'fn main() { let mut n = 1;'; for ((i = 0; i < 64; i++)); do echo "n += f$i(n) & 7;"; done; echo 'println!("{n}"); }'
} > "$T/alloc.rs"
for ((i = 0; i < 96; i++)); do
    echo "pub const fn count$i() -> u64 { let mut i = 0; while i < $((40 + i)) { i += 1; } i } pub const A$i: [u64; 3] = [count$i(), 2, 3];"
    echo "pub const fn hidden$i() -> impl Copy { let mut x = 1u64; x = x.wrapping_mul(3) ^ 5; x ^ A$i[0] }"
    echo "pub const SIZE$i: [u8; 3] = { let x = hidden$i(); [std::mem::size_of_val(&x) as u8, 1, 2] };"
    echo "pub fn sized$i<const M: usize>(n: usize) -> u8 { SIZE$i[(n + M) % 3] }"
    echo "pub fn shown$i<const M: usize>() -> usize { let x = hidden$i(); std::mem::size_of_val(&x) + M }"
done > "$T/lib.rs"
{
    echo 'use lib::*; fn main() { let mut n = 0;'
    for ((i = 0; i < 96; i++)); do echo "n = n * 3 % 1000003 + sized$i::<1>(n) as usize + shown$(((i + 1) % 96))::<2>();"; done; echo 'println!("{n}"); }'
} > "$T/uses.rs"
"$D" --edition 2021 --crate-type rlib --crate-name lib "$T/lib.rs" -o "$T/liblib.rlib" || exit 1
for f in tests/core/{51_fmt,53_byte_str}.rs "$T/alloc.rs" "$T/uses.rs"; do
    more=(); [ "$f" != "$T/uses.rs" ] || more=(--edition 2021 --extern "lib=$T/liblib.rlib")
    "$D" "$f" "${more[@]}" -j 1 -o "$T/one" || exit 1; bad=0
    for ((i = 0; i < N; i++)); do perl -e 'alarm 30; exec @ARGV' "$D" "$f" "${more[@]}" -j 8 -o "$T/x" 2>"$T/e" && cmp -s "$T/one" "$T/x" || { bad=$((bad + 1)); head -3 "$T/e"; }; done
    [ $bad = 0 ] || { echo "BAD $f: $bad of $N with -j 8"; exit 1; }
done
echo "races: 4 programs $N times ok"
