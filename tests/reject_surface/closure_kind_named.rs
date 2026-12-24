fn call(mut f: impl FnMut()) { f() }
fn main() { let s = String::new(); let f = || drop(s); call(f); }
