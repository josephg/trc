// E0277
fn h<T: ?Sized>(t: &T) { let _x = *t; } fn main() {}
