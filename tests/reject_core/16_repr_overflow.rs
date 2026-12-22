#[repr(u8)] enum E { A = 255, B } fn main() { let _ = E::B as u8; }
