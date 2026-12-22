mod m { pub fn g() {} fn f() {} }
use m::{g, f};
fn main() { g(); f(); }
