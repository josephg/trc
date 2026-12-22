// E0038
fn num(n: usize) { let _ = n; }
trait A { fn f<T>(&self, t: T); } impl A for u8 { fn f<T>(&self, t: T) {} } fn main() { let x = &1u8 as &dyn A; }
