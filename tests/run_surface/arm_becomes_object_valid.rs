trait A { fn d(&self) -> u8; }
struct O; impl A for O { fn d(&self) -> u8 { 1 } }
struct Q<'a>(&'a u8); impl<'a> A for Q<'a> { fn d(&self) -> u8 { 1 } }
fn a<'r>(i: u8, a: &'r dyn A) -> &'r dyn A { let a = match i { 1 => &O, _ => a }; a }
fn e<'r>(i: u8, a: &'r (dyn A + 'r), q: &'r Q<'r>) -> &'r (dyn A + 'r) { let b = if i == 1 { q } else { a }; b }
fn main() {}
