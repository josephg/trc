use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn ap(d: D, f: impl Fn(&D) -> u8) -> u8 { f(&d) }
fn main() { let k = D(1); let n = ap(D(2), |d| d.0 + k.0); show!(n); let m = ap(D(3), move |d| { let _l = D(4); if d.0 > 2 { panic!("x") } k.0 }); show!(m); }
