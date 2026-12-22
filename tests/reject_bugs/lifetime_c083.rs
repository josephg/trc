trait Tr<'a> {}
struct A<'a, T>(&'a T) where T: Tr<'_>; fn main() {}
