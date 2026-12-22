extern "C" { fn putchar(c: i32) -> i32; }
fn p(n: u8) { unsafe { putchar(n as i32); } }

struct W<T>(T);
trait A { fn f(&self) -> W<Self>; }
fn main() {}
