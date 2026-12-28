use lab::*; fn f(b: bool) -> u8 { if b { 3 } else { loop { if b { continue } return 4 } } }
fn main() { show!(f(true), f(false)); }
