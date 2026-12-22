// rustc: error[E0308]: mismatched types
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn say(n: i64) { num(n); ch(32); }
enum Opt<T> { None, Some(T) } fn main() { let x = Opt::Some(3u8); match x { Opt::None::<u16> => say(1), Opt::Some(y) => say(y as i64) } }
