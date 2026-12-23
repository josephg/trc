// Macros that make items, called like ones that core has for itself or lets others use, and called in bodies.
macro_rules! common { ($n:ident, $x:expr) => { fn $n() -> u32 { $x } } }
macro_rules! scale { ($($n:ident)*) => { $(struct $n; impl $n { fn v(&self) -> u32 { stringify!($n).len() as u32 } })* } }
mod inner { macro_rules! int_impl { ($n:ident) => { pub const $n: u32 = 9; } } int_impl! { NINE } pub(crate) use int_impl as made; }
use inner::made;
fn f() -> u32 { common! { g, 7 } let common = g(); common + h() + h2() }
fn h() -> u32 { { scale! { Abc De } Abc.v() + De.v() } }
fn h2() -> u32 { made! { TEN } let t = TEN; { macro_rules! common { ($t:ty) => { static S: $t = 4; } } common! { u32 } t + S } }
fn main() {
    println!("{} {}", f(), inner::NINE);
}
