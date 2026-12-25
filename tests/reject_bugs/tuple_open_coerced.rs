fn a<S: ?Sized>(_: &(u8, S)) {} fn b() { let x: &(u8, [u8]) = &(1u8, [1u8, 2]); a(x) }
fn main() {}
