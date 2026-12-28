use lab::*; struct D(&'static str); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn main() { let t = (D("a"), D("b")); let f = move || { let x = t.0; show!("run", x.0); let _r = &t.1; }; f(); show!("end"); }
