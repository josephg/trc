trait T { async fn r(&self, n: i32) -> i32; } impl T for u8 { async fn r(&self, n: i32) -> i32 { self.r(n).await } }
fn main() {}
