use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn two(a: D, b: u8) -> u8 { a.0 + b }
fn f(o: Option<u8>) -> Option<u8> { Some(two(D(1), o?)) }
fn main() { show!(f(Some(4))); show!(f(None)); }
