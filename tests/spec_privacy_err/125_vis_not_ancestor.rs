// E0742: `pub(in ..)` of a module that is no ancestor
mod a { pub fn f() {} }
mod b { pub(in crate::a) fn g() {} } //~
fn main() { a::f(); }
