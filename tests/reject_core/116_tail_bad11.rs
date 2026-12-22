// E0277
fn f<T: ?Sized>(t: Option<&[T]>) {} fn main() { }
