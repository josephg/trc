// A macro of another crate with the name of one of the prelude, imported, whose expansion has items.
//@ a.rs
pub trait C { fn cc(self) -> u8; } impl C for u8 { fn cc(self) -> u8 { self } }
#[macro_export] macro_rules! assert_eq { ($a:expr, $b:expr) => { $crate::assert_eq!(@ $a, $b) }; (@ $a:expr, $b:expr) => {{ if $a == $b { use $crate::C; println!("{}", $a.cc()); } }} }
#[macro_export] macro_rules! matches { ($a:expr) => {{ struct S(u8); impl S { fn new() -> S { S($a) } } S::new().0 }} }
//@ main.rs: a
use a::{assert_eq, matches};
mod n { pub fn f() -> bool { matches!(Some(1), Some(_)) } }
fn main() { assert_eq!(1, 1); println!("{} {}", matches!(5), n::f()); }
//@ expected
1
5 true
