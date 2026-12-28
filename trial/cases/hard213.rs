use lab::*; fn all(v: &[u8], f: impl Fn(&u8) -> Option<u8>) -> Option<u8> { let mut n = 0; for x in v { n += f(x)?; } Some(n) }
fn main() { let lim = 5; show!(all(&[1, 2], |x| { let y = if *x < lim { Some(*x) } else { None }?; Some(y * 2) })); show!(all(&[1, 9], |x| if *x < lim { Some(*x) } else { None })); }
