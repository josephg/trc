use lab::*; fn main() { let s = String::from("a"); let f = || { let g = || { let t = s; t.len() }; g() }; show!(f()); }
