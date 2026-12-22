union U { a: u8, b: i32, c: &'static u8 } fn main() {} fn f(u: U) { let U { a: _a } = u; }
