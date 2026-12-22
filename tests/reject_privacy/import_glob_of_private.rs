mod m { mod n { pub fn f() {} } }
use m::n::*;
fn main() { f(); }
