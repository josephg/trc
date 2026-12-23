// A `$` at the end of brackets is itself.
extern "C" { fn putchar(c: i32) -> i32; }
fn n(x: i64) { if x > 9 { n(x / 10); } unsafe { putchar(48 + (x % 10) as i32); } }
fn nl(x: i64) { n(x); unsafe { putchar(10); } }
macro_rules! token { [+] => { 1 }; [$] => { 2 }; [$x:ident] => { 3 }; [([$] $x:tt)] => { stringify!($x).len() } }
macro_rules! hand { ($x:tt) => { token!($) } }
fn main() { let l = [token![+], token![$], token![a], token!(([$] bcde)), hand!(a)]; for x in l { nl(x as i64); } }
