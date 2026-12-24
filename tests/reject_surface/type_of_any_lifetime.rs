trait Foo<T> { type A; }
struct S<I: for<'x> Foo<&'x u8>> { field: I::A } //~ ERROR
fn main() {}
