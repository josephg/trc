struct R<'a>(&'a u8);
fn f() -> R<'_> { loop {} } fn main() {}
