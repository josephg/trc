// E0308: what the bound says comes before the expected type
trait A<X> { fn a(&self) -> X; }
impl A<u8> for u8 { fn a(&self) -> u8 { 1 } }
impl<T> A<u16> for T { fn a(&self) -> u16 { 2 } }
fn f(t: impl A<u8>) -> u16 { t.a() }
fn main() { f(1u8); }
