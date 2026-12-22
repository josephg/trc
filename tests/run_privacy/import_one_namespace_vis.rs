mod m { mod x { pub fn y() {} } pub fn x() {} pub fn z() { x::y() } } pub use m::x;
fn main() { x(); m::z(); }
