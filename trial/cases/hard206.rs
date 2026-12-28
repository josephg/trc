use lab::*; fn f(n: u8) -> char { if n < 1 { 'a' } else if n < 2 { 'b' } else if n < 3 { 'c' } else if n < 4 { 'd' } else { 'e' } }
fn main() { show!(f(0), f(1), f(2), f(3), f(9)); }
