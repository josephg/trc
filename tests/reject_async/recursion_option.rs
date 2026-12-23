async fn fut() {} async fn p(x: u32) { let a = Some(p(x)); fut().await; }
fn main() { p(1); }
