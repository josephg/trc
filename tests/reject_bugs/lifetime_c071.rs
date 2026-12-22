struct R<'a>(&'a u8);
struct A { x: R } fn main() {}
