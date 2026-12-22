#[repr(packed)] struct S { a: u8, b: u32 } fn main() { let s = S { a: 1, b: 2 }; let _r = s.b.clone(); }
