// flags: -C panic=unwind
// What a panic passes and what it does not: fns with arguments on the stack, big frames, saved registers, C code that calls back.
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe, UnwindSafe};
extern "C-unwind" { fn qsort(a: *mut u8, n: usize, z: usize, f: extern "C-unwind" fn(*const i32, *const i32) -> i32); }
extern "C-unwind" fn cmp(a: *const i32, b: *const i32) -> i32 { let (a, b) = unsafe { (*a, *b) }; if a == 3 || b == 3 { resume_unwind(Box::new("three")) } a - b }
#[inline(never)] fn many(a: u64, b: u64, c: u64, d: u64, e: u64, f: u64, g: u64, h: u64, i: u64, j: [u64; 5], k: u8, v: &[u64]) -> u64 { a + b + c + d + e + f + g + h + v[i as usize] + j[4] + k as u64 }
#[repr(align(64))] #[derive(Clone, Copy)] struct Wide(u8);
#[inline(never)] fn wide(n: usize, v: &[u8]) -> usize { let w = [Wide(1); 3]; let p = &w[n % 3] as *const _ as usize; let q = std::hint::black_box(p) % 64; q + if n == 0 { v[n + v.len()] as usize } else { wide(n - 1, v) + w[1].0 as usize } }
#[inline(never)] fn huge(n: usize) -> usize { let mut a = [0u8; 100_000]; a[n % 7] = 3; std::hint::black_box(&mut a); let s: usize = a.iter().map(|x| *x as usize).sum(); s / (n - 9) }
trait Shape { fn area(&self, k: i32) -> i32; }
struct A; struct B(i32);
impl Shape for A { fn area(&self, k: i32) -> i32 { 100 / k } }
impl Shape for B { fn area(&self, k: i32) -> i32 { self.0.checked_mul(k).unwrap() } }
fn what<R: std::fmt::Debug>(n: &str, f: impl FnOnce() -> R + UnwindSafe) { match catch_unwind(f) { Ok(r) => println!("{n}: {r:?}"), Err(_) => println!("{n}: caught") } }
fn state(n: u32) -> (u64, u64, f64, f64) {
    let (mut a, mut b, mut c, mut d) = (1u64, 2u64, 0.5f64, 0.25f64);
    for i in 0..n { let r = catch_unwind(AssertUnwindSafe(|| { a += i as u64; d += c; if i % 2 == 1 { let z = [1u8, 2]; z[std::hint::black_box(i as usize) + 1]; } b += a; c *= 1.5; })); if r.is_err() { b ^= 1; } }
    (a, b, c, d)
}
fn main() {
    what("many", || many(1, 2, 3, 4, 5, 6, 7, 8, 1, [9; 5], 10, &[1, 2]));
    what("many!", || many(1, 2, 3, 4, 5, 6, 7, 8, 2, [9; 5], 10, &[1, 2]));
    what("wide", || wide(3, &[1]));
    what("huge", || huge(9)); what("huge", || huge(10));
    let l: [&dyn Shape; 2] = [&A, &B(1 << 20)];
    for k in [0, 3, 5000] { for (i, s) in l.iter().enumerate() { let s = AssertUnwindSafe(s); what(&format!("shape {i} {k}"), move || { let s = s; s.area(k) }); } }
    what("nested", || { what("in", || None::<u8>.unwrap()); let x: Result<u8, String> = Err("no".into()); x.expect("outer") });
    println!("{:?}", state(9));
    let mut v = [5, 1, 4, 3, 2]; let p = v.as_mut_ptr();
    let r = catch_unwind(|| unsafe { qsort(p as *mut u8, 5, 4, cmp) }); println!("qsort {:?}", r.unwrap_err().downcast_ref::<&str>());
    let f: fn(i32) -> i32 = |x| 10 / x; what("ptr", move || f(0));
    what("iter", || (0..5).map(|x| 10 / (3 - x)).sum::<i32>());
    let it = catch_unwind(|| { let v: Vec<u32> = Vec::new(); v[0] }); println!("{}", it.is_err());
    what("again", || match catch_unwind(|| [1, 2][std::hint::black_box(2)]) { Ok(x) => x, Err(e) => resume_unwind(e) });
    println!("end");
}
