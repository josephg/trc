use lab::*; fn main() { let mut b = Box::new((1, 2)); let mut f = || b.0 += 5; f(); show!(b.0, b.1); }
