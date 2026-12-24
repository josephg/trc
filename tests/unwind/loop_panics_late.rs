// What panics in the first round of a loop does so behind what comes before it there.
use std::{cell::Cell, panic::{catch_unwind, AssertUnwindSafe}};
#[inline(never)] fn index(a: &mut [u64; 4], l: &[u64], k: usize) -> u64 { let (mut s, mut i) = (0, 0); loop { a[i & 3] = 7; s ^= l[k]; i += 1; if i > 2 { return s; } } }
#[inline(never)] fn product(a: &mut u64, k: u32, m: u32) -> u32 { let (mut s, mut i) = (0, 0u32); loop { *a = i as u64 + 7; s ^= k * m; i = i.wrapping_add(1); if i > 2 { return s; } } }
#[inline(never)] fn sum(c: &Cell<u64>, k: u64, m: u64) -> u64 { let (mut s, mut i) = (0, 0u64); loop { c.set(i.wrapping_add(7)); s ^= k + m; i = i.wrapping_add(1); if i > 2 { return s; } } }
#[inline(never)] fn slice(a: &Cell<u64>, l: &[u64], k: usize) -> usize { let (mut s, mut i) = (0, 0usize); loop { a.set(9); s ^= l[k..].len(); i = i.wrapping_add(1); if i > 2 { return s; } } }
#[inline(never)] fn guard(l: &[u64], k: usize) -> u64 { struct G<'a>(&'a Cell<u64>); impl Drop for G<'_> { fn drop(&mut self) { println!("g {}", self.0.get()); } } let c = Cell::new(1); let _g = G(&c); let (mut s, mut i) = (0, 0u64); loop { c.set(i.wrapping_add(4)); s ^= l[k]; i = i.wrapping_add(1); if i > 2 { return s; } } }
#[inline(never)] fn two(l: &[u64], m: &[u64], j: usize, k: usize) -> u64 { let (mut s, mut i) = (0, 0u64); loop { s ^= l[j]; s ^= m[k]; i = i.wrapping_add(1); if i > 2 { return s; } } }
#[inline(never)] unsafe fn load(p: *mut u64, q: *const u64) -> u64 { let (mut s, mut i) = (0u64, 0u64); loop { *p = i; s = s.wrapping_mul(3).wrapping_add(*q); i = i.wrapping_add(1); if i > 2 { return s; } } }
#[inline(never)] fn atomic(a: &std::sync::atomic::AtomicU32, l: &[u64], k: usize) -> u64 { let (mut s, mut i) = (0, 0u64); loop { a.fetch_add(1, std::sync::atomic::Ordering::Relaxed); s ^= l[k]; i = i.wrapping_add(1); if i > 2 { return s; } } }
fn said(f: impl FnOnce() -> u64) -> String { match catch_unwind(AssertUnwindSafe(f)) { Ok(x) => x.to_string(), Err(e) => e.downcast_ref::<String>().cloned().unwrap_or_else(|| e.downcast_ref::<&str>().unwrap().to_string()) } }
fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    let l = std::hint::black_box([3u64, 4]);
    for k in std::hint::black_box([1usize, 5]) {
        let mut a = [1; 4]; println!("{} {a:?}", said(|| index(&mut a, &l, k)));
        let mut a = 1; println!("{} {a}", said(|| product(&mut a, 1 << 30, k as u32) as u64));
        let c = Cell::new(1); println!("{} {}", said(|| sum(&c, u64::MAX - 3, k as u64)), c.get());
        let c = Cell::new(1); println!("{} {}", said(|| slice(&c, &l, k) as u64), c.get());
        println!("{}", said(|| guard(&l, k)));
        println!("{} {}", said(|| two(&l, &l[1..], k, k + 1)), said(|| two(&l, &l[1..], 0, k)));
        let c = std::sync::atomic::AtomicU32::new(1); println!("{} {c:?}", said(|| atomic(&c, &l, k)));
    }
    let mut x = 5; let p = &raw mut x; println!("{} {x}", unsafe { load(p, p) });
}
