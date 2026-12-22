extern "C" { fn putchar(c: i32) -> i32; }
fn p(n: u8) { unsafe { putchar(n as i32); } }

trait A { fn f(&self, o: Self) {} }
fn main() {}
