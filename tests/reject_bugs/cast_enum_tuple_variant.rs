#[repr(u8)] enum K { Foo() = 1, B {} = 2, C = 3 } fn main() { let _ = K::Foo() as u8; let _ = K::B {} as u8; let _ = K::C; }
