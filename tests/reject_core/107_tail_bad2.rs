// E0277
struct H<T: ?Sized> { a: u8, t: T } fn f(h: H<str>) {} fn main() {}
