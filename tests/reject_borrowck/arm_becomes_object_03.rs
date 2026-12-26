// lifetime
trait A { fn d(&self) -> u8; }
struct O; impl A for O { fn d(&self) -> u8 { 1 } }
struct Q<'a>(&'a u8); impl<'a> A for Q<'a> { fn d(&self) -> u8 { 1 } }
fn d<'r>(i: u8, a: &'r (dyn A + 'r)) -> &'r (dyn A + 'static) { let b = if i == 1 { &O } else { a }; b } //~ ERROR
fn main() {}
