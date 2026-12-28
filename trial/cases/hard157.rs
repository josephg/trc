use lab::*; struct S { n: u8 }
impl S { fn get(&self) -> u8 { self.n } fn set(&mut self, n: u8) { self.n = n } fn eat(self) -> u8 { self.n } }
fn main() { let mut s = S { n: 1 }; s.set(2); let r = &mut s; r.set(3); let rr = &r; show!(rr.get()); let b = Box::new(s); show!(b.get(), b.n, b.eat()); }
