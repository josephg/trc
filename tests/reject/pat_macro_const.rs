// What was matched as an expression is a pattern only if the macro in it makes a literal.
macro_rules! name { () => { C } }
macro_rules! some { ($a:expr, $v:expr) => { match $v { Some($a) => 1, _ => 0 } } }
const C: i32 = 3;
fn main() { println!("{}", some!(name!(), Some(3))); }
