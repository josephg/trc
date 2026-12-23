trait T { async fn f(&self) -> i32; } impl T for u8 { async fn f(&self) -> u8 { 1 } }
fn main() {}
