// The same names of files, modules, types, fns and statics everywhere.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod x;
mod y;
struct S(i64);
impl S { fn get(&self) -> i64 { self.0 } }
static N: i64 = 1;
fn main() { p(S(N).get()); p(x::S(x::N).get()); p(x::x::S(x::x::N).get()); p(y::x::S(y::x::N).get()); p(x::x::x::S(x::x::x::N).get()); }
