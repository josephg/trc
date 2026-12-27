// Nothing is known for certain here, though the last values would overflow.
#![allow(dead_code, unused_assignments, unused_macros)]
use std::hint::black_box as b;
fn change(_: &mut i32) {}
fn give() -> (i32, i32) { (i32::MAX, 0) }
macro_rules! say { ($e:expr) => { println!("{}", $e) } }
macro_rules! one { ($x:ident) => { $x + 1 } }
fn a() { let (hi, z) = give(); println!("{} {}", hi + 1, 1 / z); }
fn c() { let mut hi = i32::MAX; change(&mut hi); println!("{}", hi + 1); }
fn d() { let hi = i32::MAX; if b(false) { println!("{}", hi - 1); } }
fn e() { let (mut hi, z) = (i32::MAX, 0); hi -= 1; println!("{} {}", hi + 1, z + 1); }
fn f() { let hi = b(i32::MAX); println!("{}", hi + 1); }
fn g(hi: i32) { println!("{}", hi + 1); }
fn h() { let hi = i32::MAX; let hi = b(hi); say!(hi + 1); }
fn i() { let z = 0; if z != 0 { println!("{}", 1 / z); } }
fn j() { let v = [1, 2, 3]; let (i, n) = (2, 3); println!("{}", v[i] + n); }
fn k() { let mut z = 0; for i in 0..3 { println!("{}", z + i); z += 1; } println!("{}", 10 / z); }
fn main() {
    d();
    e();
    i();
    j();
    k();
}
