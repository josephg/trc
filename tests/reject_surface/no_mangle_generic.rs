struct S<T>(T);
impl<T> S<T> { #[unsafe(no_mangle)] pub fn f() {} } //~ ERROR
fn main() {}
