use lab::*; struct S { a: u8, b: u8, n: u8 }
impl Index<bool> for S { type Output = u8; fn index(&self, i: bool) -> &u8 { show!("index"); if i { &self.a } else { &self.b } } }
impl IndexMut<bool> for S { fn index_mut(&mut self, i: bool) -> &mut u8 { show!("index_mut"); self.n += 1; if i { &mut self.a } else { &mut self.b } } }
fn main() { let mut s = S { a: 1, b: 2, n: 0 }; s[true] = 5; let x = s[true] + s[false]; s[false] += x; show!(s.a, s.b, s.n); }
