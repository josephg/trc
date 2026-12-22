struct R<'a>(&'a u8);
fn f() -> R { loop {} } fn main() {}
