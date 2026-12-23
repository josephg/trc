async fn p(x: u32) { let a = (1, p(x)); a.1.await; }
fn main() { p(1); }
