struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8);
fn f(x: Q) -> R { loop {} } fn main() {}
