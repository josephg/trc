use lab::*; fn main() { let mut t = (1, 2); let s = t.0 + { t.0 = 5; t.1 } + t.0; show!(s); }
