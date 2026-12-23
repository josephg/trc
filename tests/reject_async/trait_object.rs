trait T { async fn f(&self) -> i32; } fn g(x: &dyn T) {}
fn main() {}
