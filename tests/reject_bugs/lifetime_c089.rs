struct R<'a>(&'a u8);
enum E { A(R) } fn main() {}
