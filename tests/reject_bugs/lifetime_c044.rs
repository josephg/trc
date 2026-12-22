trait Tr<'a> {}
fn f<T: Tr<'_>>(x: T) {} fn main() {}
