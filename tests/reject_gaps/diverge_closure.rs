// rustc: error[E0277]: the trait bound `!: A` is not satisfied
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn say(n: i64) { num(n); ch(32); }
trait A { fn a() { say(8); } } impl A for () {} fn g<T: A, F: FnOnce() -> T>(f: F) { T::a(); } fn main() { g(|| loop {}); g(|| { loop {} }); g(|| { loop {}; }); }
