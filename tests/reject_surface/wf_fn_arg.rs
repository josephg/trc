struct S<T: Copy>(T); fn f<T, F: Fn(S<T>)>(f: F) {} fn main() {}
