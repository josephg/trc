// A panic goes through a fn with the calling convention of Windows.
use std::panic::catch_unwind;
#[cfg(target_arch = "x86_64")]
extern "win64-unwind" fn boom(a: u8, b: f64) -> f64 { if a > 2 { panic!("boom {b}") } b }
#[cfg(not(target_arch = "x86_64"))]
extern "C-unwind" fn boom(a: u8, b: f64) -> f64 { if a > 2 { panic!("boom {b}") } b }
#[inline(never)]
fn all(n: u8) -> (f64, u64) {
    let (x, y) = (std::hint::black_box(1.5), std::hint::black_box(7u64));
    let r = catch_unwind(|| boom(n, 2.0));
    (x + if r.is_err() { 100.0 } else { 0.0 }, y)
}
fn main() { println!("{:?} {:?}", all(1), all(3)); }
