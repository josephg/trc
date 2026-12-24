// A file that a macro has `mod de;` for, with macros that make items in its bodies.
macro_rules! root { () => { mod de; } }
root!();
fn main() { println!("{} {}", de::f(false), de::g(false)); }
