struct S(u8); fn main() { match S(1) { 1..=3 => {} _ => {} } }
