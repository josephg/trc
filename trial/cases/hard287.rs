use lab::*; fn dbl(x: u8) -> u8 { x * 2 }
fn main() { let all = [dbl, |x| x + 1, |x: u8| x - 1]; let mut n = 5; for f in vec![all[0], all[1], all[2]] { n = f(n); } show!(n); let p: fn(u8) -> u8 = if n > 3 { dbl } else { |_| 0 }; show!(p(2)); }
