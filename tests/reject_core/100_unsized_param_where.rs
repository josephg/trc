// E0277
trait Q { fn q<U>(&self, u: &U) {} }
impl Q for u8 {}
fn f<T>(t: &T) where T: ?Sized { 1u8.q(t) }
fn main() { }
