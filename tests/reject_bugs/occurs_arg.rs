struct L<T>(T); fn f<T>(a: T, b: L<T>) {} fn mk<T>() -> T { loop {} } fn main() { let x = mk(); f(x, L(L(x))); }
