trait M<T: Copy> {} struct S<T: M<U>, U>(T, U); fn main() {}
