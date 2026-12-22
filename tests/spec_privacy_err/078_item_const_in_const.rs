// E0603: a private const in another const
mod a { const C: i32 = 1; pub fn g() -> i32 { C } }
const D: i32 = a::C + 1; //~
fn main() { a::g(); let _d = D; }
