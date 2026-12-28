use lab::*; fn f(o: Option<u8>) -> u8 { if let Some(x) = o { x } else if let None = o { 9 } else { 0 } }
fn main() { show!(f(Some(3)), f(None)); }
