// `#[macro_export]` and `use` of macros reach files that come before the definition.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod user;
mod defs;
mod user2 { use crate::defs::local; pub fn n() -> i64 { local!() + crate::exported!(1) } }
fn main() { p(user::n()); p(user2::n()); p(exported!(5)); }
