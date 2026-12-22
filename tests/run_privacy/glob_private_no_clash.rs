mod m { fn x() {} pub fn z() { x() } } mod n { pub fn x() {} } use m::*; use n::*;
fn main() { x(); z(); }
