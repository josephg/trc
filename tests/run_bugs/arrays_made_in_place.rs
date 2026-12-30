// Large arrays are made where they belong and not copied there: the thread has no room for one more.
#[inline(never)] fn f(a: &[u8], b: &[u8]) -> usize { a.len() + b.len() }
fn two() -> usize { let mut a = [91u8; 600000]; let mut b = [0u8; 600000]; a[3] = 1; b[4] = 2; f(&a[..], &b[..]) }
struct S { a: [u8; 600000], b: u8 }
fn new() -> S { S { a: [0; 600000], b: 1 } }
fn arms(n: u8) -> usize { let s = if n == 1 { new() } else { S { a: [1; 600000], b: n } }; f(&s.a, &s.a) + s.b as usize }
static mut LARGE: [u8; 1024 * 1024 * 64] = [0; 1024 * 1024 * 64];
fn on(size: usize, g: fn() -> usize) -> usize { std::thread::Builder::new().stack_size(size).spawn(g).unwrap().join().unwrap() }
fn main() { println!("{} {}", on(1_500_000, two), on(2_100_000, || arms(3))); unsafe { LARGE[5] = 1; println!("{}", LARGE[5] + LARGE[6]); } }
