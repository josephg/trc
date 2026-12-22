fn f(_: &u8) {} fn main() { let p: *const u8 = &1; f(p); }
