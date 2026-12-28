use lab::*; fn main() { let s = String::from("x"); let f = || { let _ = s; }; f(); show!(s); }
