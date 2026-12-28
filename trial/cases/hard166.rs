use lab::*; struct S(Vec<u8>);
impl Deref for S { type Target = Vec<u8>; fn deref(&self) -> &Vec<u8> { show!("deref"); &self.0 } }
impl DerefMut for S { fn deref_mut(&mut self) -> &mut Vec<u8> { show!("deref_mut"); &mut self.0 } }
fn main() { let mut s = S(Vec::new()); s.push(3); s[0] = 4; show!(s[0]); let r = &mut s[0]; *r += 1; let q = &s[0]; show!(*q); }
