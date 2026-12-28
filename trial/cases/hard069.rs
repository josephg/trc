use lab::*; fn main() { let mut n = 1; let mut f = || { let mut g = |k: i32| { n += k; n }; g(1) + g(2) }; let r = f(); show!(r, n); }
