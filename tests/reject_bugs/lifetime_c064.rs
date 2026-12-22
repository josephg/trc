fn f<'a, 'b: 'c>(x: &'a u8, y: &'b u8) -> &'a u8 { x } fn main() {}
