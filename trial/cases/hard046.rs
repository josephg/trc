use lab::*; fn main() { let mut a = 1; let mut b = 2; (a, b) = (b, a); show!(a, b); let mut c = 0; (_, c) = (a, b); show!(c); }
