// rustc: error[E0415]: identifier `b` is bound more than once in this parameter list
fn main() { let f = |(a, b): (u8, u8), b: u8| 1; }
