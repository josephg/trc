fn foo<F: Fn()>(f: F) { FnOnce::call_once(f, ()); }
fn main() {}
