struct S<T: Copy>(T); trait X<T> {} fn f<T>() where u8: X<S<T>> {} fn main() {}
