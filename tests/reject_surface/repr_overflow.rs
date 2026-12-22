#[repr(u8)] enum A { B = 255, C } fn main() { let _ = A::C as u8; }
