union U { a: u8, b: i32, c: &'static u8 } fn main() {} fn f(u: U) { let _u = U { a: 1, ..u }; }
