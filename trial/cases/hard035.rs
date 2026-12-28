use lab::*; fn p(s: &str) -> usize { show!(s); 0 }
fn main() { let mut v = Vec::new(); v.push(String::new()); v[p("left")] += { p("right"); "xy" }; show!(v[0]); }
