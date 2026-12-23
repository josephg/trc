// flags: -O -C debug-assertions=on
// A panic in a callee of a callee, from a value in parts.
extern "C" { fn putchar(c: i32) -> i32; }
fn say(c: u8) -> u32 { unsafe { putchar(c as i32); putchar(10); } c as u32 }
#[inline(never)] fn b<T>(x: T) -> T { x }
fn half(x: u32) -> Option<u32> { if x % 2 == 0 { Some(x / 2) } else { None } }
fn q(x: u32) -> Option<u32> { half(half(x)?) }
fn main() { say(48 + q(b(12)).unwrap() as u8); let x = q(b(10)); say(b'x'); let y = x.unwrap(); say(48 + y as u8); }
