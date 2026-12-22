struct D(i32);
impl Drop for D { fn drop(&mut self) {} }
struct P { a: D, b: D }
fn mk() -> D { D(1) }
fn take<T>(_: T) {}
fn main() { let d = mk(); let mut i = 0; while i < 2 { take(d); i += 1; } }
