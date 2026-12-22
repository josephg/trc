extern "C" { fn putchar(c: i32) -> i32; }
fn p(n: u8) { unsafe { putchar(n as i32); } }

trait A { type T; }
impl A for u8 { type T = [u8]; }
fn main() {}
