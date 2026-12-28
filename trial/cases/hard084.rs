use lab::*; struct D(&'static str); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn main() { let d = D("held"); let e = D("lent"); let f = move || { let _r = &d; show!("run"); }; f(); f(); drop(f); show!(e.0); }
