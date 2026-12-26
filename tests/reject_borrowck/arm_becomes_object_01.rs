// lifetime
trait A { fn d(&self) -> u8; }
struct O; impl A for O { fn d(&self) -> u8 { 1 } }
struct Q<'a>(&'a u8); impl<'a> A for Q<'a> { fn d(&self) -> u8 { 1 } }
fn b<'r, 'x>(i: u8, a: &'r (dyn A + 'x)) -> &'r (dyn A + 'static) { let a = match i { 1 => &O, _ => a }; a } //~ ERROR
fn main() {}
