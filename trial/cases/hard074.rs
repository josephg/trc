use lab::*; fn once(f: impl FnOnce() -> usize) -> usize { f() }
fn main() { let s = String::from("abc"); show!(once(|| { let t = s; t.len() })); let mut n = 0; once(|| { n += 1; 0 }); show!(n); }
