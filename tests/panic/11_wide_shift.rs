extern "C" { fn putchar(c: i32) -> i32; }
fn f(a: u128, b: u128) -> u128 { a >> b } fn main() { unsafe { putchar(65 + f(1 << 127, 127) as i32); putchar(66 + f(5, 1 << 64) as i32); } }
