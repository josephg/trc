// A macro that is known only by an import defines macros for the code behind it.
extern "C" { fn putchar(c: i32) -> i32; }
fn p(n: i32) { if n > 9 { p(n / 10); } unsafe { putchar(48 + n % 10); } }
fn l(n: &[i32]) { for n in n { p(*n); unsafe { putchar(32); } } unsafe { putchar(10); } }
mod q {
    macro_rules! i { ($n:ident $e:expr) => { macro_rules! $n { () => { $e } } } }
    macro_rules! f { ($n:ident $e:expr) => { fn $n() -> i32 { $e } i! { $n $e + 100 } } }
    macro_rules! twice { ($a:ident $b:ident) => { use crate::q::i as again; again!($a 5); again! { $b 6 } } }
    macro_rules! items { ($n:ident) => { macro_rules! $n { ($m:ident) => { fn $m() -> i32 { 9 } } } } }
    pub(crate) use {f, i, items, twice};
}
use q::*;
i!(a 1);
i! { b a!() + 1 }
f!(c 3);
twice!(d e);
items!(make);
make!(made);
make! { made2 }
mod inner {
    use crate::q::i;
    pub fn g() -> i32 { a!() * 10 }
    i!(x 7);
    pub fn h() -> i32 { x!() + b!() }
    i!(last 70);
    pub mod deep { pub fn k() -> i32 { last!() } }
}
struct S;
impl S { fn m() -> i32 { d!() + e!() } }
const N: usize = b!();
i!(x 40);
fn main() {
    l(&[a!(), b!(), c(), c!()]);
    l(&[inner::g(), inner::h(), inner::deep::k(), S::m()]);
    l(&[made(), made2(), [0u8; N].len() as i32, x!()]);
}
