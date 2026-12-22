// E0603: a private const as the length of an array in a signature
mod a { const N: usize = 1; pub fn g() -> usize { N } }
fn f(_: [u8; a::N]) {} //~
fn main() { a::g(); }
