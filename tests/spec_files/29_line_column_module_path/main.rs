// `line!`, `column!`, `file!` and `module_path!` in other files, also through macros defined elsewhere.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
fn say(s: &str) { let b = s.as_bytes(); for i in 0..b.len() { unsafe { putchar(b[i] as i32); } } p(-1); }
// The last `n` characters.
fn tail(s: &str, n: usize) { let b = s.as_bytes(); for i in b.len() - n..b.len() { unsafe { putchar(b[i] as i32); } } p(-1); }
macro_rules! here { () => { p(line!() as i64) } }
#[macro_use] mod m;
mod a;
#[path = "odd/name.rs"] mod q;
fn main() { a::f(); a::b::f(); q::f(); here!(); there!(); tail(file!(), 7); say(module_path!()); }
