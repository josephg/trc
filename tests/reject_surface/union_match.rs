union U { a: u8, b: i32, c: &'static u8 } fn main() {} fn f(u: U) -> u8 { unsafe { match u { U { a: 1 } => 1, U { b: 2 } => 2 } } }
