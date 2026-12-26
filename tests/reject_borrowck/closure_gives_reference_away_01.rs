// E0596
fn any<T>() -> T { loop {} } fn go<T, F: FnOnce() -> T>(f: F) -> T { f() }
fn a4(x: &mut u8) { let l = Some(move || *x += 1).map(|f| f()); } //~ ERROR
fn main() {}
