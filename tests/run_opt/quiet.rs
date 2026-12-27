// A callee that writes nothing but its result leaves alone what is known of memory; one that writes, itself or through what it calls, does not.
use std::{cell::Cell, hint::black_box};
#[derive(Clone, Copy)] struct V { l: [u64; 8] }
#[inline(never)] fn reads(l: &[u64], n: usize) -> u64 { let mut s = 0; for i in 0..n { s = s * 31 + l[i % l.len()]; } if s == 77 { panic!("no") } s }
#[inline(never)] fn makes(l: &[u64], n: u64) -> V { let mut v = V { l: [n; 8] }; for (i, x) in l.iter().enumerate() { v.l[i % 8] ^= x.rotate_left(i as u32) } v }
#[inline(never)] fn through(l: &[u64], c: &Cell<u64>) -> u64 { let s = reads(l, 9); c.set(c.get() + s % 10 + 1); s }
#[inline(never)] fn deeper(l: &[u64], c: &Cell<u64>, n: u64) -> u64 { if n == 0 { through(l, c) } else { deeper(l, c, n - 1) + 1 } }
#[inline(never)] fn own(mut v: V, n: usize) -> u64 { for i in 0..8 { v.l[(i + n) % 8] += i as u64 } v.l.iter().sum() }
static mut COUNT: u64 = 0;
#[inline(never)] fn counts(l: &[u64]) -> u64 { unsafe { COUNT += 1 } reads(l, 3) }
#[inline(never)] fn all(l: &mut [u64; 4], c: &Cell<u64>, p: *mut u64) -> [u64; 9] {
    let mut r = [0; 9];
    r[0] = l[0] + c.get(); let a = reads(l, 7); r[1] = l[0] + c.get() + a;
    let v = makes(l, a); r[2] = v.l[3] ^ l[1]; let mut w = makes(&v.l, 3); r[3] = own(w, 2) + w.l[0]; w.l[0] = 5; r[4] = own(w, 1) + w.l[0];
    r[5] = through(l, c) + c.get(); r[6] = deeper(l, c, 3) * 1000 + c.get();
    unsafe { *p += 1; r[7] = counts(l) + COUNT + *p; let x = COUNT; counts(l); r[8] = COUNT * 10 + x + *p; }
    r
}
fn main() { let (mut l, c, mut x) = ([1, 2, 3, 4], Cell::new(5), 9); println!("{:?}", all(&mut l, &c, &mut x)); println!("{:?} {} {x}", black_box(l), c.get()); }
