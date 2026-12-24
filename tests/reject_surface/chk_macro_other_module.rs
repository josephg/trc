macro_rules! m { () => { 1 } }
mod o { macro_rules! m { () => { 2 } } pub(crate) use m; }
mod a { use crate::o::m; pub fn f() -> i32 { m!() } }
fn main() { a::f(); }
