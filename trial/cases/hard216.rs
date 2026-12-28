use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn run(f: impl FnOnce() -> u8) -> u8 { f() }
fn go(o: Option<u8>) -> u8 { let d = D(1); let f = move || { let e = d; e.0 }; match o { Some(n) => run(f) + n, None => 0 } }
fn main() { show!(go(Some(5))); show!(go(None)); }
