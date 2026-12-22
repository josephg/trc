// the `n` method cannot be invoked on a trait object
fn num(n: usize) { let _ = n; }
trait V { fn n(&self) -> usize where Self: Sized { 5 } } impl V for u8 {} fn main() { let v: &dyn V = &1u8; num(v.n()); }
