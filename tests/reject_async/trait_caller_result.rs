trait T { async fn f(&self) -> i32; } async fn g<X: T>(x: X) -> u8 { x.f().await }
fn main() {}
