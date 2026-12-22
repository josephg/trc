struct R<'a>(&'a u8);
fn f(x: &R) -> R { loop {} } fn main() {}
