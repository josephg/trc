extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: isize) { if n < 0 { unsafe { putchar(45); } num(-n); return; } if n > 9 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn p(n: isize) { num(n); unsafe { putchar(10); } }
mod m { pub struct S { n: usize, pub k: usize } const N: usize = 4; pub const C: S = S { n: N, k: 5 }; impl S { const P: usize = C.n; } pub struct A { pub a: [u8; C.n], b: [u8; S::P] } enum H { X = 3 } pub enum E { V = H::X as isize + super::Q as isize } }
enum F { A = m::E::V as isize } struct B([u8; m::C.k]); const Q: usize = 7; type T = [u8; m::C.k + F::A as usize];
fn main() { p(core::mem::size_of::<m::A>() as isize); p(F::A as isize); p(core::mem::size_of::<B>() as isize); p(core::mem::size_of::<T>() as isize); }
