trait A { type G<'a, 'b>; }
impl A for u8 { type G<'a, 'b> = &'a u8 where 'a: 'b; } //~ ERROR
fn main() {}
