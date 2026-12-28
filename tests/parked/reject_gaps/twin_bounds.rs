trait A {} trait B {} struct S<T>(T); impl A for u8 {} impl B for u16 {}
impl<T: A> S<T> { fn m(&self) {} } impl<T: B> S<T> { fn m(&self) {} } fn main() {}
