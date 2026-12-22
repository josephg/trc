struct D(i32);
impl Drop for D { fn drop(&mut self) {} }
struct P { a: D, b: D }
fn mk() -> D { D(1) }
fn take<T>(_: T) {}
const C: i32 = { let _x = D(1); 7 }; fn main() { let _ = C; }
