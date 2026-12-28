use lab::*; fn want(s: String) -> usize { s.len() }
fn main() { let x = Default::default(); let n = want(x); show!(n); }
