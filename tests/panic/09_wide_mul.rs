extern "C" { fn putchar(c: i32) -> i32; }
fn f(a: i128, b: i128) -> i128 { a * b } fn main() { unsafe { putchar(65 + (f(1 << 63, -1 << 64) >> 127) as i32); putchar(66 + (f(1 << 63, 1 << 64) >> 127) as i32); } }
