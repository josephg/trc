use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn pick<T>(a: T, b: T, f: bool) -> T { if f { a } else { b } }
fn main() { show!(pick(1, 2, true)); let d = pick(D(1), D(2), false); show!(d.0); }
