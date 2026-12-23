// E0308: what the bound says comes before the expected type
trait D { type V; fn v(&self) -> Self::V; }
impl D for u8 { type V = u8; fn v(&self) -> u8 { *self } }
fn g<X, T: D<V = X>>(t: T) -> X { t.v() }
fn f<T: D<V = u8>>(t: T) -> u16 { g(t) }
fn main() { f(1); }
