// The text of a crate has the tokens that its own edition gives it: `c"x"` is one from 2021 on, and `a"x"` an error.
//@ a.rs: ; --edition 2021
use std::panic::Location as L;
pub fn f<T>() -> [u32; 4] { [(c"a", L::caller().column()).1, (c"bcd", L::caller().column()).1, (c"efghij", L::caller().column()).1, (c"klmno", L::caller().column()).1] }
//@ b.rs: ; --edition 2018
use std::panic::Location as L;
macro_rules! two { ($a:ident $b:literal, $c:expr) => { ($b, $c).1 } }
pub fn f<T>() -> [u32; 4] { [two!(a"x", L::caller().column()), two!(a1"xyz", L::caller().column()), two!(k"xyz", L::caller().column()), two!(a1"xyzabcde", L::caller().column())] }
//@ c.rs: a b io ; --edition 2018
pub fn f() { for x in a::f::<u8>().iter().chain(&b::f::<u8>()) { io::n(*x as i64); } }
//@ main.rs: a b c io ; --edition 2021
fn main() { c::f(); for x in a::f::<u16>().iter().chain(&b::f::<u16>()) { io::n(*x as i64); } }
//@ expected
37
71
108
144
41
78
114
156
37
71
108
144
41
78
114
156
