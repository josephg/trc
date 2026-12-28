use lab::*; fn e(b: bool) -> u8 { let f = if b { |x: u8| x + 1 } else { |x: u8| x + 2 }; f(1) }
fn main() { show!(e(true), e(false)); }
