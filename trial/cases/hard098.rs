use lab::*; fn f(o: Option<i32>) -> i32 { match o { Some(x) if x > 10 => x, Some(x) if { let y = x * 2; y > 10 } => -x, Some(_) => 1, None => 0 } }
fn main() { show!(f(Some(11)), f(Some(6)), f(Some(2)), f(None)); }
