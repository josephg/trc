mod m { mod q { pub fn f() {} } pub use self::q as r; }
fn main() { m::r::f(); }
