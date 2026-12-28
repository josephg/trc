use lab::*; fn pick(b: bool) -> fn(u8) -> u8 { if b { |x| x + 1 } else { |x| x * 2 } }
fn main() { show!(pick(true)(5), pick(false)(5)); }
