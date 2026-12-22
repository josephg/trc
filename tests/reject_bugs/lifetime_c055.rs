struct R<'a>(&'a u8);
fn f<T: Fn() -> R>(x: T) {} fn main() {}
