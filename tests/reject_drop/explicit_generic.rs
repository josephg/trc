struct D(i32);
impl Drop for D { fn drop(&mut self) {} }
struct P { a: D, b: D }
fn mk() -> D { D(1) }
fn take<T>(_: T) {}
fn f<T: Drop>(mut t: T) { t.drop(); } fn main() { f(mk()); }
