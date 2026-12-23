struct N; trait T { async fn f(&self) -> impl Copy; } impl T for u8 { async fn f(&self) -> impl Copy { N } }
fn main() {}
