use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn pick<T>(a: T, b: T, first: bool) -> T { if first { a } else { b } }
fn swap<T>(p: (T, T)) -> (T, T) { let (a, b) = p; (b, a) }
fn main() { show!(pick(1, 2, false)); let d = pick(D(1), D(2), true); show!("picked", d.0); let (a, _) = swap((D(3), D(4))); show!(a.0); }
