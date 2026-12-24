struct A<T>(T); impl<T> A<T> { fn f() -> [u8; std::mem::size_of::<Self>()] { loop {} } } fn main() {}
