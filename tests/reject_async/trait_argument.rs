trait T { async fn f(&self, x: i32); } impl T for u8 { async fn f(&self, x: u8) {} }
fn main() {}
