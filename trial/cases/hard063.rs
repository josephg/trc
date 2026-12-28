use lab::*; fn main() { let s = String::from("ab"); let f = || s; let t = f(); show!(t); }
