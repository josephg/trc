// E0382
fn any<T>() -> T { loop {} } fn go<T, F: FnOnce() -> T>(f: F) -> T { f() }
fn a29(x: &mut u8, c: bool) { let mut l = || { let y = if c { &*x } else { x }; *y }; l(); l(); } //~ ERROR
fn main() {}
