// Bodies of other crates that are compiled in the program find the names of their own edition's prelude.
//@ new.rs:; --edition 2021
pub fn size<T: TryInto<u8>>(x: T) -> i64 { match x.try_into() { Ok(v) => v as i64, Err(_) => -1 } }
#[inline] pub fn from(x: i32) -> i64 { u8::try_from(x).map_or(-2, |v| v as i64) }
//@ old.rs:; --edition 2018
pub trait My { fn try_into(self) -> i64; } impl My for i32 { fn try_into(self) -> i64 { self as i64 + 1000 } }
pub fn own<T: Copy>(x: i32, _: T) -> i64 { x.try_into() }
//@ mid.rs: new old; --edition 2015
extern crate new; extern crate old;
pub fn both<T: Copy>(t: T) -> i64 { ::new::size(77i32) + ::old::own(1, t) }
//@ main.rs: new old mid io; --edition 2018
use std::fmt::Write;
struct W; impl Write for W { fn write_str(&mut self, s: &str) -> std::fmt::Result { io::s(s); Ok(()) } }
fn main() { io::n(new::size(300i32)); io::n(new::size(200u64)); io::n(new::from(5)); io::n(new::from(-5)); io::n(old::own(5, 'a')); io::n(mid::both(2u8)); writeln!(W, "{:?}", [1u8, 2]).unwrap(); }
//@ expected
-1
200
5
-2
1005
1078
[1, 2]
