// E0308: what the bound says comes before the expected type
trait A<X> { fn a(&self) -> X; }
impl A<u8> for u8 { fn a(&self) -> u8 { 1 } }
impl<T> A<u16> for T { fn a(&self) -> u16 { 2 } }
struct W<T>(T); impl<T> W<T> where T: A<u8> { fn g(&self) -> u16 { self.0.a() } }
fn main() { W(1u8).g(); }
