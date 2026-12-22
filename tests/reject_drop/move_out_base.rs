struct D(i32);
impl Drop for D { fn drop(&mut self) {} }
struct P { a: D, b: D }
fn mk() -> D { D(1) }
fn take<T>(_: T) {}
struct O { d: D, e: D } impl Drop for O { fn drop(&mut self) {} } fn main() { let o = O { d: mk(), e: mk() }; let _p = O { d: mk(), ..o }; }
