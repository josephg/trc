use lab::*; fn p(n: u8) -> u8 { show!(n); n }
fn main() { for i in p(1)..p(4) { show!(i); if i == 2 { break } } }
