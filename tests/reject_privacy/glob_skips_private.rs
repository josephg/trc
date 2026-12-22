mod m { fn f() {} pub fn g() {} }
use m::*;
fn main() { g(); f(); }
