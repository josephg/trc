// E0433: `pub(in ..)` of a module that does not exist
mod a { pub(in crate::nope) fn g() {} } //~
fn main() {}
