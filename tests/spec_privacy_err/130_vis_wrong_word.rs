// E0704: `pub(name)` without `in`
mod a { pub(a) fn g() {} } //~
fn main() {}
