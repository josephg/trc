// E0277
fn f<T: ?Sized>(t: &T) -> usize { size_of::<T>() } fn main() { num(f("a")); }
