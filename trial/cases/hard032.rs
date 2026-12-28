use lab::*; fn p(s: &str) -> usize { show!(s); 0 }
fn main() { let mut a = [1usize; 3]; a[p("left")] += { p("right"); 4 }; show!(a[0]); }
