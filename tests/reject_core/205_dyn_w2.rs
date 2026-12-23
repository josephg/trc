// E0161
fn num(n: usize) { let _ = n; }
trait A { fn f(self) -> usize; } impl A for u8 { fn f(self) -> usize { self as usize } } fn main() { let d: &dyn A = &3u8; num((*d).f()); }
