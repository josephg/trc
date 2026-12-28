use lab::*; fn f(o: Option<u8>) -> u8 { let Some(x) = o else { return 0 }; x + 1 }
fn main() { show!(f(Some(3)), f(None)); }
