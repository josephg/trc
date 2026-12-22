// E0277
struct H<T> { a: u8, t: T } fn f(h: &H<str>) {} fn main() {}
