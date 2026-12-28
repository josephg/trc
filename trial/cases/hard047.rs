use lab::*; fn p(b: bool) -> bool { show!(b); b }
fn main() { let r = p(false) && p(true) || p(true) && !p(false); show!(r); let mut n = 0; let _ = p(true) || { n = 1; true }; show!(n); }
