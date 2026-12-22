// rustc: error[E0308]: mismatched types
fn main() { let f = u8::wrapping_add; f(1u16, 2); }
