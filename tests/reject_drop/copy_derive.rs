struct D(i32);
impl Drop for D { fn drop(&mut self) {} }
struct P { a: D, b: D }
fn mk() -> D { D(1) }
fn take<T>(_: T) {}
#[derive(Clone, Copy)] struct C(i32); impl Drop for C { fn drop(&mut self) {} } fn main() {}
