use std::future::Future; trait T { async fn f(&self) -> i32; } impl T for u8 { fn f(&self) -> impl Future<Output = u8> { async { 1 } } }
fn main() {}
