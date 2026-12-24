trait A { type B; }
impl A for u8 { type B<'a> = &'a u8; } //~ ERROR
fn main() {}
