// What a macro makes of its call, matched as an expression, is a pattern only if it is a literal.
macro_rules! name { () => { N }; }
macro_rules! ex { ($t:expr) => { $t }; }
macro_rules! ex2 { ($t:expr) => { ex!($t) }; }
const N: i32 = 5;
fn main() { match 5 { ex2!(name!()) => {} _ => {} } }
