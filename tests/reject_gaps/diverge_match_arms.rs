// rustc: error[E0277]: the trait bound `!: A` is not satisfied
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn say(n: i64) { num(n); ch(32); }
trait A { fn mk() -> Self; fn a(&self) { say(5); } } impl A for () { fn mk() {} } fn g<T: A>() -> T { let x = T::mk(); x.a(); x }
fn f(c: u8) -> u8 { match c { 0 => return 1, 1 => g(), _ => loop {} }; 3 } fn main() { say(f(0) as i64); say(f(1) as i64); }
