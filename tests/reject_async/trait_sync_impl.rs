trait T { async fn f(&self) -> i32; } impl T for u8 { fn f(&self) -> i32 { 1 } }
fn main() {}
