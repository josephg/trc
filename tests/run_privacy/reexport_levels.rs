mod a { pub(crate) fn f() {} mod b { pub fn g() {} pub(super) fn h() {} } pub(crate) use self::b::g as g1; pub use self::b::g; use self::b::h; pub fn i() { h(); f() } }
pub(crate) use a::f;
pub use a::g;
fn main() { f(); g(); a::i(); a::g1(); }
