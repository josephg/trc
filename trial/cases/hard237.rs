use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn g(_: D, n: u8) -> u8 { n }
fn main() { let r = loop { let x = g(D(1), match 4 { 4 => break 5, n => n }); show!(x); }; show!(r); let s = 'a: { let _d = D(2); g(D(3), { if r == 5 { break 'a 8 } 1 }) }; show!(s); }
