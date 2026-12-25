trait Tr<'a> { fn f(&self) {} }
fn both<'a, 'b, T: Tr<'a> + Tr<'b>>(_: T) {}
fn main() {}
