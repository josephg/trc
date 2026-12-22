extern "C" { fn putchar(c: i32) -> i32; }
fn p(n: u8) { unsafe { putchar(n as i32); } }

trait B {}
trait A: B { fn f(self) {} }
fn main() {}
