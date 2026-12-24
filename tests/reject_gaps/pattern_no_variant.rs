struct S(u8); fn main() { match S(1) { S::B => {} _ => {} } }
