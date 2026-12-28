use lab::*; fn f(n: u8) -> usize { let r: &[u8] = match n { 0 => &[], 1 => &[1], _ => &[1, 2] }; r.len() }
fn main() { show!(f(0), f(1), f(2)); }
