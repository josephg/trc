struct R<'a>(&'a u8); trait Ge { type N; }
impl Ge for R<'_> { type N = R; } fn main() {}
