fn call(f: impl Fn()) { f() }
fn main() { let s = String::new(); call(|| drop(s)); }
