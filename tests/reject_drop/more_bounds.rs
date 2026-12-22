struct D(i32);
impl Drop for D { fn drop(&mut self) {} }
struct P { a: D, b: D }
fn mk() -> D { D(1) }
fn take<T>(_: T) {}
trait V {} struct G<T>(T); impl<T: V> Drop for G<T> { fn drop(&mut self) {} } fn main() {}
