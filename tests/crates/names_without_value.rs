// Variants with braces are no values, nor are constructors that `#[non_exhaustive]` keeps in their crate; globs that clash in another crate are a lint; an `impl` for a type that turns out to be `dyn` of it.
//@ a.rs:
pub enum E { S { x: u8 }, #[non_exhaustive] N { x: u8 }, #[non_exhaustive] T(u8), #[non_exhaustive] U }
#[non_exhaustive] pub struct P(pub u8); #[non_exhaustive] pub struct Q;
mod m1 { pub fn generic<T>() -> usize { size_of::<T>() } } mod m2 { pub fn generic() {} }
pub use m1::*; pub use m2::*;
//@ main.rs: a
#![allow(ambiguous_glob_imports)]
use a::E::{N, S, T, U}; use a::{P, Q};
const S: u8 = 1; const N: u8 = 2; const T: u8 = 3; const U: u8 = 4; const P: u8 = 5; const Q: u8 = 6;
mod o { pub enum E { S { x: u8 } } pub use E::S; pub fn S() -> u8 { 7 } }
mod g { use a::E::*; pub fn f() -> i32 { let N = 1; let S = 2; N + S } }
trait Sub<I>: std::ops::Index<I> {}
trait Project { type Ty: ?Sized; }
impl Project for () { type Ty = dyn Sub<u8, Output = i32>; }
impl std::ops::Index<u8> for <() as Project>::Ty { type Output = i32; fn index(&self, _: u8) -> &i32 { &8 } }
struct X; impl std::ops::Index<u8> for X { type Output = i32; fn index(&self, _: u8) -> &i32 { &9 } } impl Sub<u8> for X {}
fn main() {
    println!("{S} {N} {T} {U} {P} {Q} {} {}", o::S(), g::f());
    if let o::S { x } = (o::E::S { x: 3 }) { println!("{x}"); }
    println!("{}", a::generic::<u32>());
    let x: &dyn Sub<u8, Output = i32> = &X;
    println!("{}", { let b: &dyn std::ops::Index<u8, Output = i32> = &X; b[1] } + (x as *const _ as *const u8 as usize != 0) as i32);
}
//@ expected
1 2 3 4 5 6 7 3
3
4
10
