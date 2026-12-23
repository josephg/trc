// E0308: what the bound says comes before the expected type
trait B<X> { type O; fn b(&self) -> Self::O; }
impl B<u8> for u8 { type O = u8; fn b(&self) -> u8 { 1 } }
impl<T> B<u16> for T { type O = u16; fn b(&self) -> u16 { 2 } }
fn f<T: B<u8, O = u8>>(t: T) -> u16 { B::b(&t) }
fn main() { f(1u8); }
