use lab::*; struct S { v: (u8, String), n: u8 }
impl Deref for S { type Target = (u8, String); fn deref(&self) -> &(u8, String) { show!("deref"); &self.v } }
impl DerefMut for S { fn deref_mut(&mut self) -> &mut (u8, String) { show!("deref_mut"); self.n += 1; &mut self.v } }
fn main() { let mut s = S { v: (1, String::from("a")), n: 0 }; s.0 += 1; s.1.push('b'); let l = s.1.len(); let (a, _) = *s; show!(a, l, s.n); }
