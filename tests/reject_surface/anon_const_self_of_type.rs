struct S<'a> { a: &'a [u8; Self::N] } //~ ERROR generic `Self` types
impl S<'_> { const N: usize = 4; }
fn main() {}
