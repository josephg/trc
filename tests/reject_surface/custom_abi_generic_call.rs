fn call(f: impl Fn()) { f() }
unsafe extern "custom" { fn f(); }
fn main() { call(f); } //~ ERROR
