// Modules whose names look like something else: a crate's, the root file's, a primitive type's, a builtin attribute's.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod lib;
mod path;
mod test;
mod std_;
mod _x;
mod X2;
mod sub { pub mod main; }
fn main() { p(lib::n()); p(path::n()); p(test::n()); p(std_::n()); p(_x::n()); p(X2::n()); p(sub::main::main()); }
