// E0433: `pub(in ..)` of something that is no module
mod a { pub(in crate::S) fn g() {} } //~
struct S;
fn main() {}
