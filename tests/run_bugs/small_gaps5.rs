// Fns of blocks that are `extern "Rust"`, macros that give a const parameter, generics before the `{` of an `if`, `let x;` where a static has that name elsewhere.
#![allow(warnings)]
extern "C" { fn putchar(c: i32) -> i32; }
fn n(x: u64) { if x > 9 { n(x / 10); } unsafe { putchar(48 + (x % 10) as i32); } } fn p(x: u64) { n(x); unsafe { putchar(10); } }
mod a { extern "Rust" { pub fn bugs_gap5(x: &str, y: (u64, u64, u64)) -> (u64, u64, u64); } }
mod b { #[no_mangle] fn bugs_gap5(x: &str, y: (u64, u64, u64)) -> (u64, u64, u64) { (y.2, y.1 + x.len() as u64, y.0) } }
struct S<const N: usize>; macro_rules! l { ($x:ident) => { $x }; () => { { 2 } } }
fn c<const N: usize>() -> (S<{ l!(N) }>, [u8; l!(N)]) { let v: [u8; l!(N)] = [7; l!(N)]; (S, v) }
enum E<T> { A, B(T) } struct F<T>(T);
fn d(q: usize) -> u64 {
    let mut r = 0;
    if let E::A = E::B::<u8>(4) { r += 100; } else { r += 1; }
    if let E::A = E::A::<u8> { r += 2; } else { r += 100; }
    match q as u8 { 5 => { r += 4; } _ => {} }
    while q as u8 as u64 != 5 { r += 100; break; }
    if q as *const u8 as *const F<u8> == 5 as *const F<u8> { r += 8; }
    if (q as u8) < 6 { r += 16; }
    if q as u8 >= 6 { r += 100; } else { r += 32; }
    r
}
fn e() -> u64 { static x: u64 = 5; x } fn f() -> u64 { let x; x = if true { [6, 7] } else { [8, 9] }[1]; x }
fn main() { let r = unsafe { a::bugs_gap5("abc", (1, 2, 3)) }; p(r.0); p(r.1); p(r.2); p(c::<3>().1.len() as u64); let z = [0; l!()]; p(z.len() as u64); p(d(5)); p(e() + f()); }
