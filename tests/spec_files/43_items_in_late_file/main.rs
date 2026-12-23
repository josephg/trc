// A file that a macro declares has fns whose bodies call macros that make items, which only that file defines.
macro_rules! parts { () => { mod shapes; } }
parts!();
fn main() { println!("{} {} {}", shapes::area(false), shapes::area(true), shapes::named()); }
