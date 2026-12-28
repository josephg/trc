use lab::*; fn stop() -> ! { panic!("stop") } fn f(n: u8) -> u8 { let x: u8 = match n { 0 => stop(), 1 => return 9, 2 => loop { break 4 }, _ => n }; x + 1 }
fn main() { show!(f(1), f(2), f(7)); f(0); }
