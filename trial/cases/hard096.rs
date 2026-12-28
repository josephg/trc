use lab::*; fn a(x: u8) -> u8 { x + 1 } fn b(x: u8) -> u8 { x + 2 } fn c(x: u8) -> u8 { x + 3 }
fn main() { for i in 0..3 { let f = match i { 0 => a, 1 => b, _ => c }; show!(f(1)); } }
