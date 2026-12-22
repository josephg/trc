// rustc: error[E0282]: type annotations needed
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn say(n: i64) { num(n); ch(32); }
trait Conv<T> { fn conv(self) -> T; } impl Conv<u8> for i64 { fn conv(self) -> u8 { 1 } } impl Conv<u16> for i64 { fn conv(self) -> u16 { 2 } } macro_rules! add { ($a:expr, $b:expr) => { $a + $b }; } fn main() { let x = add!(1u8, 5i64.conv()); say(x as i64); }
