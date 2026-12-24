const fn f(x: Result<u32, u32>) -> u32 { x.unwrap_or(1) } //~ ERROR
fn main() { f(Ok(1)); }
