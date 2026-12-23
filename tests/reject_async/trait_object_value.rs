trait T { async fn f(&self) -> i32; } impl T for u8 { async fn f(&self) -> i32 { 1 } }
fn main() { let x: &dyn T = &1u8; }
