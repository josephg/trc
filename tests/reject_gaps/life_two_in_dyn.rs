trait Tr {}
struct S<'a, 'b> { a: &'a u8, b: &'b u8, d: Box<dyn Tr + 'a + 'b> } //~ ERROR only a single explicit lifetime bound is permitted
fn main() {}
