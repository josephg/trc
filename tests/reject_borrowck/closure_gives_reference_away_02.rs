// E0382
fn any<T>() -> T { loop {} } fn go<T, F: FnOnce() -> T>(f: F) -> T { f() }
fn a11(x: &mut u8) -> u8 { let c = move || x; c(); c(); 1 } //~ ERROR
fn main() {}
