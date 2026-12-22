static M: i32 = { const fn g() -> i32 { M + 1 } g() }; fn main() { let _ = M; }
