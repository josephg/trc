// rustc: error[E0308]: mismatched types
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn say(n: i64) { num(n); ch(32); }
fn main() { let (a, b); (a, b) = (3u8, 4i64); say(a as i64); say(b); let c; let d; [c, d] = [5, 6]; say(c); say(d as i64); let e: u16 = c; }
