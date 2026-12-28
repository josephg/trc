use lab::*; fn f(s: &[u8]) -> u8 { match s { [] => 0, [x] => *x, [a, .., b] if a == b => 100, [a, rest @ ..] => *a + rest.len() as u8 } }
fn main() { show!(f(&[]), f(&[4]), f(&[4, 1, 4]), f(&[4, 1, 5])); let [a, _, c] = [1, 2, 3]; show!(a, c); let [x, ys @ ..] = [1, 2, 3]; show!(x, ys.len()); }
