// rustc: error: macro expansion ignores `{` and any tokens following
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn say(n: i64) { num(n); ch(32); }
struct S { x: i64 } macro_rules! i { ($p:path) => { $p { x: 1 } }; } macro_rules! m { ($p:path) => { i!($p) }; } fn main() { say(m!(S).x); }
