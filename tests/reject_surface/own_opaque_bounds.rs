fn f(n: u32) -> impl Sized { if n == 0 { return 1u32; } f(n - 1) + 1 }
fn main() { f(1); }
