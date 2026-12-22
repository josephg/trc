// `use` from file to file in all directions, groups, renames, `self`, `super`, re-exports through several files.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod a;
mod b;
mod c;
use a::{one, inner::{self, two}, Thing as T};
use c::*;
fn main() { p(one()); p(two()); p(inner::two()); p(b::all()); p(from_a()); let t = T { v: 9 }; p(t.v); p(t.twice()); p(last()); }
