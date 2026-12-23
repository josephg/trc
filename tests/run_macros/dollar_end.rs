// A `$` at the end of brackets is itself.
extern "C" { fn printf(f: *const u8, ...) -> i32; }
macro_rules! token { [+] => { 1 }; [$] => { 2 }; [$x:ident] => { 3 }; [([$] $x:tt)] => { stringify!($x).len() } }
macro_rules! hand { ($x:tt) => { token!($) } }
fn main() { let l = [token![+], token![$], token![a], token!(([$] bcde)), hand!(a)]; for x in l { unsafe { printf(b"%d\n\0".as_ptr(), x as i32); } } }
