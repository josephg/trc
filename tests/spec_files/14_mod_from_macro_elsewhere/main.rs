// Files are looked for where the macro is called, not where it is defined. What is loaded this way uses macros and loads more.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
#[macro_use] mod macros;
mod user;
mod user2;
load!(c);
fn main() { p(user::a::n()); p(user::i::a::n()); p(user2::a::n()); p(c::n()); p(c::d::n()); }
