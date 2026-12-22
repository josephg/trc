struct D(i32);
impl Drop for D { fn drop(&mut self) {} }
struct P { a: D, b: D }
fn mk() -> D { D(1) }
fn take<T>(_: T) {}
enum E { A(D), B } impl Drop for E { fn drop(&mut self) {} } fn main() { match E::B { E::A(d) => take(d), E::B => {} } }
