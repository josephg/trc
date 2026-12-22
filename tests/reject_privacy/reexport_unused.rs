mod a { mod m { pub(super) fn f() {} } pub use self::m::f; }
fn main() { }
