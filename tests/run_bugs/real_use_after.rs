#![feature(decl_macro)]
// Macros in a body that make items: a `use` behind the call names one, and one is defined by a `macro` there.
mod w {
    pub macro weak { ($n:ident) => ( const $n: i32 = 5; ) }
    macro_rules! make { ($n:ident) => ( fn $n() -> i32 { 6 } ) }
    pub(crate) use make as mk;
}
fn f() -> i32 { weak!(A); use crate::w::weak; A }
fn g() -> i32 { mk!(b); let x = b(); 0 + { use crate::w::weak; weak!(A); x + A + { mk!(c); c() } } + { use crate::w::{mk, weak as z}; z!(B); B } } use crate::w::mk;
fn h() -> i32 { #[cfg(off)] use crate::nothing::weak; use crate::w::*; weak!(A); A }
struct S;
impl S {
    fn f(&self) -> i32 {
        trait Sp { fn t(&self) -> i32; }
        impl<X> Sp for Vec<X> { fn t(&self) -> i32 { 1 } }
        macro one($T:ty) { impl Sp for $T { fn t(&self) -> i32 { 2 } } }
        one!(i32); one!(str);
        5i32.t() + "a".t() + vec![0].t()
    }
}
fn main() {
    println!("{} {} {} {}", f(), g(), h(), S.f());
    macro two($T:ty) { impl T for $T {} }
    trait T { fn t(&self) { println!("t"); } }
    two!(u8); 1u8.t();
}
