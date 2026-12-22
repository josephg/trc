use std::mem::offset_of; struct S { v: u8, p: *const S } enum E { A(u8) } mod m { pub struct P { x: u8 } } fn main() { let _ = offset_of!((u8, u8), -1); }
