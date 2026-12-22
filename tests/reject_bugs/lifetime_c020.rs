type Al<'a> = &'a u8;
fn f(x: Al, y: Al) -> &u8 { x } fn main() {}
