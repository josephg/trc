use lab::*; fn p(s: &str) -> usize { show!(s); 0 }
fn mk<T: Default>() -> [T; 1] { [T::default()] }
fn main() { let mut v = mk(); v[p("left")] += { p("right"); 1 }; let r: &[u32; 1] = &v; show!(r[0]); }
