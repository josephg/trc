fn f(_: i32) {}
fn main() { f(-Default::default()); } //~ ERROR
