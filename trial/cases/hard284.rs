use lab::*; fn f(o: Option<u8>, k: u8) -> u8 { match o { Some(x) if (|y| y + k > 5)(x) => x, Some(x) if { let g = || x == 1; g() } => 100, Some(_) => 1, None => 0 } }
fn main() { show!(f(Some(4), 3), f(Some(1), 0), f(Some(2), 0), f(None, 0)); }
