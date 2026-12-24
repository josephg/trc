struct Ref<'a>(&'a u8);
trait Tr { const R: Ref; } //~ ERROR implicit elided lifetime not allowed here
fn main() {}
