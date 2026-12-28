use lab::*; fn f(o: Option<u8>) -> u8 { let x = match o { Some(x) => x, None => return 9 }; x + 1 }
fn main() { show!(f(Some(1)), f(None)); }
