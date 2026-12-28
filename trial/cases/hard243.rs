use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
struct R<'a> { a: &'a D, n: u8 }
fn main() { let r = R { a: &D(1), n: { let _t = D(2); 3 } }; show!(r.a.0, r.n); let q = { let _u = D(4); &D(5) }; show!(q.0); let z = if r.n == 3 { &D(6) } else { &D(7) }; show!(z.0); show!("end"); }
