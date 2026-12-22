// Re-exports make things of private modules reachable, under other names, through several steps, at reduced visibility.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod facade {
    mod inner {
        pub fn f() -> i64 { 1 }
        pub struct S { pub v: i64 }
        impl S { pub fn get(&self) -> i64 { self.v } }
        pub enum E { A, B(i64) }
        pub mod deep { pub const K: i64 = 5; pub trait Tr { fn tr(&self) -> i64 { 6 } } impl Tr for i64 {} }
        pub(crate) fn only_crate() -> i64 { 7 }
        pub(super) fn only_facade() -> i64 { 8 }
    }
    pub use self::inner::f;
    pub use self::inner::{S as Struct, E::{self, B as Bee}, deep};
    pub use inner::deep::{K, Tr as _, Tr};
    pub(crate) use inner::only_crate as oc;
    use inner::only_facade;
    pub fn of() -> i64 { only_facade() }
    pub mod again { pub use super::inner::*; }
}
use facade::*;
pub use facade::again::deep::K as K2;
fn main() {
    p(f()); p(Struct { v: 2 }.get()); p(match Bee(3) { E::A => 0, E::B(n) => n }); p(match E::A { E::A => 4, _ => 0 }); p(K); p(1i64.tr()); p(facade::oc()); p(of());
    p(facade::again::f()); p(facade::deep::K); p(K2); p(oc()); p(facade::again::only_crate());
}
