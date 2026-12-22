fn f() {} const X: usize = f as fn() as usize; fn main() { let _ = X; }
