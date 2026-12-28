use lab::*; fn p(s: &str) -> usize { show!(s); 0 }
fn main() { let mut a = [0usize; 3]; a[p("left")] = p("right"); show!(a[0]); }
