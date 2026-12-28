// Cause of box55: `Box::new` in an fn whose `T` is that of the impl, called for the allocator in its place.
use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { tick(); show!("drop", self.0); } } fn mk(n: u8) -> D { tick(); D(n) }
trait Me { fn me(self, n: u8) -> Self; } impl Me for (D, D) { fn me(self, n: u8) -> (D, D) { let (a, b) = self; if n > 1 { (b, a) } else { (a, b) } } }
impl<T: Me> Me for Box<T> { fn me(self, n: u8) -> Box<T> { if n > 0 { return Box::new((*self).me(n)); } self } }
fn put<T>(x: T) -> Box<T> { Box::new(x) }
fn main() { for n in 0..3 { let b = put((mk(1), mk(2))).me(n); show!(b.0.0, b.1.0); } }
