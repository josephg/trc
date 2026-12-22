struct P(*const u8); trait F { fn b(&self) -> impl Sized; } fn s<T: Send>(_: T) {} fn g<T: F>(t: T) { s(t.b()) } fn main() {}
