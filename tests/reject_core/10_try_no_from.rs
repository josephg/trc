struct A; struct B;
fn e() -> Result<i32, A> { Err(A) }
fn f() -> Result<i32, B> { Ok(e()?) }
fn main() { let _ = f(); }
