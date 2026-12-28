use lab::*; fn f(o: Option<u8>) -> u8 { let x = match o { Some(x) => x, None => return 0 }; let y: u8 = if x > 5 { panic!("big") } else { x }; y + 1 }
fn g() -> ! { panic!("g") }
fn main() { show!(f(None), f(Some(3))); let _h: fn() -> ! = g; f(Some(9)); }
