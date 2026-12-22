const fn f(a: *const u8) -> usize { a as usize } fn main() { f(&1); }
