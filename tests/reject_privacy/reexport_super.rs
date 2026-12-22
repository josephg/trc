mod a { pub mod m { pub(super) fn f() {} } pub(crate) use self::m::f; }
fn main() { a::f(); }
