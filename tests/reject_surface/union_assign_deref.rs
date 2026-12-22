union U { a: *mut u8, b: &'static mut u8 } fn main() {} fn f(u: U) { *u.b = 1; }
