extern "C" { fn putchar(c: i32) -> i32; }
fn p(n: u8) { unsafe { putchar(n as i32); } }

fn sz<T>(x: &T) {}
trait A { fn f(&self) { sz(self); } }
fn main() {}
