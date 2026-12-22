fn g() -> impl FnMut() -> u8 { || 1 } fn main() { let f = g(); let h: &dyn Fn() -> u8 = &f; }
