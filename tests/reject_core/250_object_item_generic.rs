// E0277
fn num(n: usize) { let _ = n; }
trait Setup { type From: Copy; } fn copy<U: Setup + ?Sized>(from: &U::From) -> U::From { *from } pub fn any<T>(t: &T) -> T { copy::<dyn Setup<From=T>>(t) } fn main() {}
