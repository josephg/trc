union U { a: *const u8 } fn s<T: Send>(_: T) {} fn main() { s(U { a: 0 as *const u8 }); }
