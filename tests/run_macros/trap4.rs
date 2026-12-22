extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
fn main() { assert_eq!(1 + 1, 2); assert_eq!(1, 1, "m"); assert_ne!(1, 2,); debug_assert!(true); debug_assert_eq!(3, 3); let mut n = 0; assert_eq!({ n += 1; n }, { n += 1; n - 1 }); out(n); let c = 'a'; assert_eq!(c, 'b', "{}", { out(9); c }); }
