struct S<'a, T>(&'a T); fn f<'a>(x: S<u8, 'a>) {} fn main() {}
