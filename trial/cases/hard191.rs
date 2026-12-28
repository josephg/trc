use lab::*; fn main() { let mut n = 0; 'a: for i in 0..5 { for j in 0..5 { if j == i { continue 'a } if i + j > 5 { break 'a } n += 1; } } show!(n); }
