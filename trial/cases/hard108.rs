use lab::*; fn main() { let mut t = (String::from("a"), 1); { let (ref a, ref mut n) = t; *n += a.len(); } show!(t.0, t.1); }
