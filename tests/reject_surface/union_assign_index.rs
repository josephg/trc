union U { b: [u8; 2] } fn main() {} fn f(mut u: U) { u.b[0] = 1; }
