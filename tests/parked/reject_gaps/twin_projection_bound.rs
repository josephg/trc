trait A { type O; } struct S<T>(T); trait U {}
impl<T: A<O = u8>> S<T> { fn m(&self) {} } impl<T: A> S<T> where T::O: U { fn m(&self) {} } fn main() {}
