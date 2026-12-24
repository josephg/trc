//! Where a loop that copies runs out of bounds: what was copied before that is there, and the panic tells the index.
use std::hint::black_box as b;
use std::panic::{catch_unwind, AssertUnwindSafe};

#[inline(never)] fn copy(s: &[u32], d: &mut [u32], a: usize, n: usize) { for i in a..n { d[i] = s[i]; } }
#[inline(never)] fn all(s: &[u32], d: &mut [u32]) { for i in 0..s.len() { d[i] = s[i]; } }
#[inline(never)] fn fill(d: &mut [u8], a: usize, n: usize) { for i in a..n { d[i] = 0; } }

fn main() {
    let s: Vec<u32> = (1..=30).collect();
    for (a, n, x, y) in [(0, 20, 30, 12), (0, 20, 12, 30), (3, 25, 20, 20), (0, 9, 8, 8), (20, 30, 5, 5), (20, 22, 5, 25), (5, 5, 0, 0), (0, 31, 30, 30)] {
        let mut d = vec![0u32; y]; let r = catch_unwind(AssertUnwindSafe(|| copy(b(&s[..x]), b(&mut d), b(a), b(n)))); println!("{} {d:?}", r.is_ok());
        let mut d = vec![0u32; y]; let r = catch_unwind(AssertUnwindSafe(|| all(b(&s[..x]), b(&mut d)))); println!("{} {d:?}", r.is_ok());
        let mut d = vec![5u8; y]; let r = catch_unwind(AssertUnwindSafe(|| fill(b(&mut d), b(a), b(n)))); println!("{} {d:?}", r.is_ok());
    }
}
