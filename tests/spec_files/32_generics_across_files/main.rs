// Generic types, traits with associated types, closures and drops with their parts in different files.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod list;
mod iter;
mod user;
fn main() { p(user::sum()); p(user::closures(5)); user::drops(); let mut l = list::List::new(0u8); l.set(250); p(l.get() as i64); }
