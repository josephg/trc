// E0038
fn num(n: usize) { let _ = n; }
trait X<T> { fn foo(&self) where T: PartialEq<Self>; } fn f(x: &dyn X<u8>) {} fn main() {}
