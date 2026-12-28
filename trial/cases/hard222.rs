use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn f(o: Option<u8>) -> Option<u8> { let t = (D(1), D(2)); let a = t.0; let n = o?; drop(t.1); Some(a.0 + n) }
fn main() { show!(f(None)); show!(f(Some(1))); }
