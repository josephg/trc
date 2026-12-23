fn f(n: u32) -> impl Sized { if n == 0 { return 1u32; } let x: u8 = f(n - 1); 1u32 }
fn main() { f(1); }
