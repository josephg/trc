use lab::*; fn f(s: &[u8]) -> u8 { match s { [] => 0, [x] => *x, [a, .., b] if a == b => 100, [a, rest @ ..] => a + rest.len() as u8 } }
fn main() { show!(f(&[]), f(&[7]), f(&[1, 2, 1]), f(&[1, 2, 3])); }
