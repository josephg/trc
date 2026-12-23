// flags: -O -C debug-assertions=on
// What is divided by is known to be 0 when compiling, in a branch that is only taken at run time.
extern "C" { fn putchar(c: i32) -> i32; }
fn say(c: u8) -> u32 { unsafe { putchar(c as i32); putchar(10); } c as u32 }
#[inline(never)] fn b<T>(x: T) -> T { x }
fn div(x: i32, y: i32) -> i32 { x / y }
fn pick(k: i32) -> i32 { if k > 3 { 0 } else { 1 } }
fn main() { let mut i = b(0); let mut s = 0; while i < 9 { say(48 + i as u8); s += if i == 5 { div(s, pick(5)) } else { div(9, pick(1)) }; i += 1; } say(s as u8); }
