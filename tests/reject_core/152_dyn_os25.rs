// E0038
fn num(n: usize) { let _ = n; }
trait A { fn f<T>(&self, t: T); } struct S<'a> { a: &'a dyn A } fn main() {}
