// Fns of `extern` blocks and type aliases with their own visibility.
mod sys { extern "C" { pub fn putchar(c: i32) -> i32; #[allow(dead_code)] fn abs(x: i32) -> i32; } pub fn a(x: i32) -> i32 { unsafe { abs(x) } } type Private = i32; pub type Public = Private; pub(super) type Mid = Public; }
fn main() { let x: sys::Public = sys::a(-72); unsafe { sys::putchar(x); } let y: sys::Mid = 10; unsafe { sys::putchar(y); } }
