#[repr(packed)] struct S { a: u8, b: (u8, u32) } fn main() { let s = S { a: 1, b: (1, 2) }; let _r = &mut { s }.a; let s = S { a: 1, b: (1, 2) }; let _q = &s.b.1; }
