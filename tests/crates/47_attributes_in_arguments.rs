// A macro passes on attributes in a form of its own, of which one is a `cfg` that is off (bitflags 1).
//@ am.rs: ; --edition 2018
#[macro_export] macro_rules! pick {
    ($(#[$done:meta])* ? #[cfg $($c:tt)*] $(? #[$rest:ident $($r:tt)*])* const $($item:tt)*) => { $crate::pick! { $(#[$done])* #[cfg $($c)*] $(? #[$rest $($r)*])* const $($item)* } };
    ($(#[$done:meta])* ? #[$next:ident $($n:tt)*] $(? #[$rest:ident $($r:tt)*])* const $($item:tt)*) => { $crate::pick! { $(#[$done])* $(? #[$rest $($r)*])* const $($item)* } };
    ($(#[$done:meta])* const $($item:tt)*) => { $(#[$done])* const $($item)* };
}
//@ main.rs: am io ; --edition 2021
struct S;
trait T { const A: i64 = 0; const B: i64 = 0; }
impl T for S {
    am::pick! { ? #[doc = "x"] ? #[cfg(all())] const A: i64 = 1; }
    am::pick! { ? #[cfg(any())] ? #[doc = "y"] const B: i64 = 2; }
}
fn f() -> i64 { struct R; impl T for R { am::pick! { ? #[cfg(any())] ? #[doc = "y"] const B: i64 = 2; } } <R as T>::B }
fn main() { io::n(<S as T>::A); io::n(<S as T>::B); io::n(f()); }
//@ expected
1
0
0
