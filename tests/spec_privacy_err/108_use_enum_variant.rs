// E0603: an import of a variant of a private enum
mod a { enum E { A } pub fn g() { let _e = E::A; } }
use a::E::A; //~
fn main() { a::g(); let _e = A; }
