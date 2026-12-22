struct L<T>(T); fn f<T>(a: T, b: L<T>) {} fn mk<T>() -> T { loop {} } fn main() { let x = mk(); let y = mk(); f(x, y); f(y, x); }
