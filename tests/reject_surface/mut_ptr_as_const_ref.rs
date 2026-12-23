// A method that takes `&self` does not take a `*mut T` for a `*const T`.
trait T { fn g(&self) -> u8 { 1 } } impl T for *const u16 {}
fn main() { let mut d = 3u16; let p = &raw mut d; p.g(); }
