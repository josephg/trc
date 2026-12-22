mod m { mod n { pub fn f() {} } }
use m::n::f;
fn main() { f(); }
