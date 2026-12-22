union U { a: u8, b: i32, c: &'static u8 } fn main() {} fn f(u: U) { unsafe { let U { a: _, b: _ } = u; } }
