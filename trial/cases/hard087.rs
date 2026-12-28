use lab::*; fn main() { let f = |o: Option<u8>| { let x = o?; Some(x + 1) }; show!(f(Some(1)), f(None)); }
