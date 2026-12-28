use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn g(n: u8) -> Result<D, u8> { if n > 1 { Err(n) } else { Ok(D(n)) } }
fn f(n: u8) -> Result<u8, u8> { let a = g(0)?; let b = g(n)?; show!(a.0, b.0); Ok(a.0 + b.0) }
fn main() { show!(f(1).is_ok()); show!(f(2).is_err()); }
