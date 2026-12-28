use lab::*; fn main() { let mut n = 0; let mut f = |k| n += k; f(2); f(3); show!(n); }
