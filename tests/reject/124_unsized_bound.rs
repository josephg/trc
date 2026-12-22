extern "C" { fn putchar(c: i32) -> i32; }
fn p(n: u8) { unsafe { putchar(n as i32); } }

trait A { fn f(&self) -> u8; }
impl A for str { fn f(&self) -> u8 { 65 } }
fn g<T: A>(x: &T) -> u8 { x.f() }
fn main() { p(g("abc")); }
