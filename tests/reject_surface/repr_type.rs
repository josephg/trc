#[repr(u8)] enum A { B = 1u16 } fn main() { let _ = A::B as u8; }
