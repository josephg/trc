async fn fut() {} trait T { async fn f(&self) -> i32; } impl T for *const u8 { async fn f(&self) -> i32 { fut().await; let x = *self; 1 } } fn send<X: Send>(x: X) {}
fn main() { let p: *const u8 = &1; send(p.f()); }
