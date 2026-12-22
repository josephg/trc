struct R<'a>(&'a u8);
fn f(x: &R<'static>) -> R { loop {} } fn main() {}
