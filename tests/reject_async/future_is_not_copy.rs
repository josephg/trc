fn f<T: Copy>(_: T) {} fn main() { let x = 5; f(async { x }); }
