union U { a: u8, b: i32, c: &'static u8 } fn main() {} fn f(mut u: U) { u.a += 1; }
