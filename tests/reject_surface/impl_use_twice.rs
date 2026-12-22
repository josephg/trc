fn f<T>(_: T) -> impl Sized + use<T, T> {} fn main() { f(1); }
