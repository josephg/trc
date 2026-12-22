extern "C" { fn putchar(c: i32) -> i32; }
fn p(n: u8) { unsafe { putchar(n as i32); } }

trait A { fn g() -> Self; fn h() -> u8 { let x = Self::g(); 1 } }
fn main() {}
