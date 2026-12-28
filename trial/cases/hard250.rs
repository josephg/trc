use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn run<F: FnOnce(bool) -> u8>(f: F, b: bool) -> u8 { f(b) }
fn main() { for b in vec![true, false] { let d = D(1); let e = D(2); let r = run(|b| if b { let x = d; x.0 } else { e.0 }, b); show!(r); } }
