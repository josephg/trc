use lab::*; struct S(Vec<u8>);
impl S { fn each(&self, mut f: impl FnMut(&u8)) { for i in 0..self.0.len() { f(&self.0[i]) } } }
fn main() { let mut s = S(Vec::new()); s.0.push(4); s.0.push(5); let mut n = 0; s.each(|x| n += *x); show!(n); }
