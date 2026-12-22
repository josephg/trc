// E0277
fn eq<T: PartialEq>(a: T, b: T) -> bool { a == b } fn g() {} fn main() { eq(g, g); }
