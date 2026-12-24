// error: cannot determine resolution
// `b` is a module by the glob import, until the last line makes it another one.
mod a { pub mod b { pub mod c {} } }
use a::*;
use b::c;
use c as b;
fn main() {}
