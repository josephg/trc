struct R<'a>(&'a u8); trait Ge { type N; }
impl Ge for R { type N = u8; } fn main() {}
