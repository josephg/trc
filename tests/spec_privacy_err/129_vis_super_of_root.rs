// E0433: `pub(super)` in the root
pub(super) fn f() {} //~
fn main() { f(); }
