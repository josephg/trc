struct D(i32);
impl Drop for D { fn drop(&mut self) {} }
struct P { a: D, b: D }
fn mk() -> D { D(1) }
fn take<T>(_: T) {}
fn main() { let d = mk(); if d.0 > 0 { take(d); } take(d); }
