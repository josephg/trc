struct D(u8); impl Drop for D { fn drop(&mut self) {} }
const X: u8 = { let d = D(3); d.0 };
fn main() { println!("{}", X); }
