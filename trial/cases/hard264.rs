use lab::*; fn f(n: u8) -> u8 { let v = vec![1, 2, 3]; show!(v.len()); n - 5 + v[n as usize - 5] }
fn main() { show!(f(6)); show!(f(4)); }
