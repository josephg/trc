// flags: -O -C debug-assertions=on
// The value is not used, but the sum may overflow: it stays, in its place between the calls.
extern "C" { fn putchar(c: i32) -> i32; }
fn say(c: u8) -> u32 { unsafe { putchar(c as i32); putchar(10); } c as u32 }
#[inline(never)] fn b<T>(x: T) -> T { x }
fn sum(a: u8, c: u8) -> u8 { a + c }
fn main() { say(b'a'); let _x = sum(b(200), b(50)); say(b'b'); let _ = sum(b(200), b(56)); say(b'c'); }
