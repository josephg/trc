// Items of a trait are as visible as the trait; a private trait works inside its module; what it does shows outside through public fns.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod a {
    trait Hidden { const K: i64; type T; fn h(&self) -> i64; fn d(&self) -> i64 { self.h() * Self::K } }
    pub struct S(pub i64);
    impl Hidden for S { const K: i64 = 3; type T = u8; fn h(&self) -> i64 { self.0 } }
    pub fn call(s: &S) -> i64 { s.d() + <S as Hidden>::K + core::mem::size_of::<<S as Hidden>::T>() as i64 }
    pub trait Open { fn o(&self) -> i64; const Z: i64 = 9; }
    impl Open for S { fn o(&self) -> i64 { self.h() + 100 } }
    pub mod b { use super::Hidden; pub fn c(s: &super::S) -> i64 { s.h() } }
    impl S { fn o(&self) -> i64 { 0 } pub fn oo(&self) -> i64 { self.o() } }
}
use a::Open as _;
fn gen<T: a::Open>(t: &T) -> i64 { t.o() + T::Z }
fn main() { let s = a::S(2); p(a::call(&s)); p(s.o()); p(a::b::c(&s)); p(gen(&s)); p(s.oo()); }
