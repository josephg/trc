trait A { type B<'a>; }
impl A for u8 { type B = u8; } //~ ERROR
fn main() {}
