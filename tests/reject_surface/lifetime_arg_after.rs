struct B<'a, T>(&'a T); fn g(x: B<u8, 'static>) {} fn main() {}
