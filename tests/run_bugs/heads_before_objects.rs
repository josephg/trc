trait G { fn g(&self) -> u64; }
#[derive(Clone, Copy)] struct Big([u64; 5]);
impl G for Big { fn g(&self) -> u64 { self.0[4] } } impl G for u8 { fn g(&self) -> u64 { *self as u64 } }
fn a(n: u32) -> impl G { if n > 0 { return a(n - 1); } 5u8 }
fn b(n: u32) -> impl G { if n > 0 { return b(n - 1); } Big([1, 2, 3, 4, 9]) }
fn main() { println!("{}", a(3).g()); println!("{}", b(3).g()); println!("{}", a(0).g()); }
