#!/bin/bash
# tests/races.sh DERUST [N]: compiles programs whose threads ask for the same things at the same moment N times (200) with -j 8. Every time the same bytes.
# The third has an allocator and tuple structs as fns, each needed by many fns at once: `G::fns` got two entries at one place, and `alloc` was `dealloc`.
# With `Konst.ty` taken back while it was read, 51 failed 67 times of 1,000 on 8 cores of leaf, 53 30 times; on the Mac never.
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
for f in tests/core/{51_fmt,53_byte_str}.rs "$T/alloc.rs"; do
    "$D" "$f" -j 1 -o "$T/one" || exit 1; bad=0
    for ((i = 0; i < N; i++)); do "$D" "$f" -j 8 -o "$T/x" 2>"$T/e" && cmp -s "$T/one" "$T/x" || { bad=$((bad + 1)); head -3 "$T/e"; }; done
    [ $bad = 0 ] || { echo "BAD $f: $bad of $N with -j 8"; exit 1; }
done
echo "races: 3 programs $N times ok"
