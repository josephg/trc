//@ q.rs
#![no_std]
#[macro_use] extern crate std;
extern crate alloc;
// Generic, so it is compiled where it is used.
pub fn f<T: Clone>(x: T, n: usize) -> alloc::vec::Vec<T> { vec![x; n] }
pub fn g<T: Clone>(x: T) -> alloc::vec::Vec<T> { println!("g"); vec![x] }
// A `;` behind an expression is an error only in the crate itself.
#[macro_export] macro_rules! all { ($($e:expr),*) => { $crate::each!([] $($e,)*); }; }
#[macro_export] macro_rules! each { ([$($d:expr,)*] $e:expr, $($r:tt)*) => { $crate::each!([$($d,)* $e,] $($r)*); }; ([$($d:expr,)*]) => { ($($d)&&*) }; }
// An alias of a type with impls for some arguments only, and what is asked of them.
pub trait B: alloc::borrow::ToOwned { type P; } impl B for str { type P = u8; }
pub struct Cow<'a, T: ?Sized + B, U> { p: *const T::P, m: core::marker::PhantomData<(&'a T, U)> } pub struct Wide; pub struct Lean;
impl<'a> Cow<'a, str, Wide> { pub const fn cs(v: &'a str) -> Self { Cow { p: v.as_ptr(), m: core::marker::PhantomData } } pub fn n(&self) -> u8 { 1 } }
impl<'a> Cow<'a, str, Lean> { pub const fn cs(v: &'a str) -> Self { Cow { p: v.as_ptr(), m: core::marker::PhantomData } } pub fn n(&self) -> u8 { unsafe { *self.p } } }
mod wide { pub type Cow<'a, T> = crate::Cow<'a, T, crate::Wide>; } pub use wide::Cow as Wow; pub type Low<'a, T> = Cow<'a, T, Lean>;
//@ main.rs: q
const H: q::Wow<str> = q::Wow::cs("Hello"); const L: q::Low<str> = q::Low::cs("Hello");
fn main() {
    println!("{:?} {:?}", q::f(1u8, 3), q::g("a"));
    if q::all!(true, 1 < 2) { println!("all"); } if q::all!(1 > 2, true) { println!("not"); }
    let x = q::all!(false); println!("{x} {}", q::all!(true));
    println!("{} {}", H.n(), L.n()); let h = q::Low::cs("x"); println!("{}", h.n());
}
//@ expected
g
[1, 1, 1] ["a"]
all
false true
1 72
120
