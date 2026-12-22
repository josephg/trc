// E0277
struct H<T>(T); struct K<T: ?Sized>(T); fn f<T: ?Sized>(t: &K<H<T>>) {} fn main() { }
