// A macro of another crate makes items in a body with a glob import from the library.
//@ am.rs: ; --edition 2018
#[macro_export] macro_rules! tm { ($e:expr) => {{ let e = $e; if false { struct As<T: Copy>(T); let _ = As(e); #[allow(unused)] let u = As(loop {}); u.0 } else { $crate::id(e) } }}; }
pub fn id(x: i64) -> i64 { x }
//@ main.rs: am io ; --edition 2018
use am::tm;
mod own { pub fn f(x: i64) -> i64 { x + 1 } }
fn a() -> i64 { use core::mem::*; tm!(tm!(1) + size_of::<u8>() as i64) }
fn b() -> i64 { use own::*; tm!(f(tm!(2))) }
fn main() { io::n(a()); io::n(b()); }
//@ expected
2
3
