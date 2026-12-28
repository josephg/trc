use lab::*; fn f(t: (Option<u8>, u8)) -> u8 { match t { (Some(1 | 2 | 3), y @ (4 | 5)) => y, (Some(x), 0) | (None, x) => x, (Some(_), _) => 99 } }
fn main() { show!(f((Some(2), 5)), f((Some(9), 0)), f((None, 8)), f((Some(9), 9))); }
