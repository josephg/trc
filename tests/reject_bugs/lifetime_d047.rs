trait G1<T> {}
struct Foo<T: G1<&u8>>(T); fn main() {}
