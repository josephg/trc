struct D(i32);
impl Drop for D { fn drop(&mut self) {} }
struct P { a: D, b: D }
fn mk() -> D { D(1) }
fn take<T>(_: T) {}
struct G<T>(T); impl Drop for G<i32> { fn drop(&mut self) {} } fn main() {}
