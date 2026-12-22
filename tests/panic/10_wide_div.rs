extern "C" { fn putchar(c: i32) -> i32; }
fn f(a: i128, b: i128) -> i128 { a / b } fn main() { unsafe { putchar(65 + f(i128::MIN, i128::MIN) as i32); putchar(66 + f(i128::MIN, -1) as i32); } }
