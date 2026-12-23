// flags: -O -C debug-assertions=on
// Of two panics the first in the source comes, behind what is printed before it.
extern "C" { fn putchar(c: i32) -> i32; }
fn say(c: u8) -> u32 { unsafe { putchar(c as i32); putchar(10); } c as u32 }
#[inline(never)] fn b<T>(x: T) -> T { x }
#[derive(Clone, Copy)] struct T { a: [u32; 3], n: usize }
fn at(t: T, i: usize) -> u32 { t.a[i] }
fn div(x: u32, y: u32) -> u32 { say(b'd'); x / y }
fn main() { let t = T { a: b([1, 2, 0]), n: 3 }; say(48 + at(t, 1) as u8); let r = div(5, at(t, 1)) + { say(b'e'); at(t, t.n) } + div(1, at(t, 2)); say(r as u8); }
