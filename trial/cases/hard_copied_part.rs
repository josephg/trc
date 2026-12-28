use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
struct P { a: D, b: D }
fn yes() -> bool { tick(); true }
fn main() {
    let v = P { a: D(1), b: D(2) };
    if yes() { let f = move || match v.b { D(5) => 1, _ => 0 }; show!(f()); } else { drop(v.a); }
    show!("end");
}
