trait T { async fn f<A>(&self, a: A); } impl T for u8 { async fn f(&self, a: u8) {} }
fn main() {}
