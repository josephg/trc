use lab::*; struct W { v: Vec<u8>, n: u8 } impl Deref for W { type Target = Vec<u8>; fn deref(&self) -> &Vec<u8> { &self.v } } impl DerefMut for W { fn deref_mut(&mut self) -> &mut Vec<u8> { self.n += 1; &mut self.v } }
fn main() { let mut w = W { v: Vec::new(), n: 0 }; w.push(5); w[0] += 2; w[0] = w[0] * 2; let k = w.len(); show!(w[0], k, w.n); for x in w.v { show!(x) } }
