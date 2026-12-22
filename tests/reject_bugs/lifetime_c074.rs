struct R<'a>(&'a u8);
struct A<'a> { x: R } fn main() {}
