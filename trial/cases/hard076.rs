use lab::*; fn main() { let t = (1u8, String::from("x")); let f = || { let (a, _) = t; a }; show!(f(), t.1); }
