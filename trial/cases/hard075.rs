use lab::*; fn each<F: FnMut(u8)>(mut f: F) { f(1); f(2); }
fn main() { let mut v = Vec::new(); each(|x| v.push(x)); show!(v); }
