// lifetime
fn any<T>() -> T { loop {} } fn go<T, F: FnOnce() -> T>(f: F) -> T { f() }
fn hr<'a, F: FnMut() -> &'a mut u8>(f: F) {} fn a23<'a>(x: &'a mut u8) { hr(move || x) } //~ ERROR
fn main() {}
