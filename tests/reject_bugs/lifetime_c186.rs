trait X<'a> { fn f(x: &'a u8) { let y: &'a u8 = x; } fn g(x: u8) { let z: &'b u8; } } fn main() {}
