use lab::*; fn main() { let b = Box::new((String::from("a"), String::from("b"))); let s = b.0; show!(s, b.1); let c = Box::new(String::from("c")); let d = *c; show!(d); }
