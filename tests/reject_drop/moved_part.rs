struct D(i32);
impl Drop for D { fn drop(&mut self) {} }
struct P { a: D, b: D }
fn mk() -> D { D(1) }
fn take<T>(_: T) {}
fn main() { let p = P { a: mk(), b: mk() }; take(p.a); take(p); }
