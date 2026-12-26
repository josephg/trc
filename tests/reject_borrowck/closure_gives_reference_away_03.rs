// E0382
fn any<T>() -> T { loop {} } fn go<T, F: FnOnce() -> T>(f: F) -> T { f() }
fn a21(x: &mut u8) -> u8 { let c = || x; *c() += 1; *x } //~ ERROR
fn main() {}
