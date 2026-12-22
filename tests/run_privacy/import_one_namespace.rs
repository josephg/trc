mod m { pub mod x { pub fn y() {} } fn x() {} pub fn z() { x() } } use m::x;
fn main() { x::y(); m::z(); }
