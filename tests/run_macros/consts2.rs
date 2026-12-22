extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
macro_rules! add { ($a:expr, $b:expr) => { $a + $b } }
const A: i32 = add!(1, 2) * 2;
const S: &str = concat!("a", "b");
static T: [i32; add!(1, 1)] = [add!(5, 5); 2];
const _: () = assert!(A == 6);
enum E { X = add!(3, 4), Y }
fn main() { out(A); strs(S); out(T[1]); out(E::Y as i32); }
