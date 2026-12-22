struct R<'a>(&'a u8);
struct A(R<'_>); fn main() {}
