mod a; mod b;
mod c { pub use crate::a::*; pub use crate::b::*; }
fn main() { c::f(); }
