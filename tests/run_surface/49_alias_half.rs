// An alias that is read for the first time in the middle of a `>>`: its own `>>` start anew.
struct I<T>(T);
trait To<U> { type X; }
impl<T, U> To<U> for T { type X = T; }
type P<T> = <T as To<I<u8>>>::X;
trait Q { fn q(&self) -> u32; }
impl Q for I<P<u8>> { fn q(&self) -> u32 { self.0 as u32 } }
impl Q for I<I<P<u16>>> { fn q(&self) -> u32 { self.0.0 as u32 + 1 } }
fn main() { assert!((I(1u8).q(), I(I(2u16)).q()) == (1, 3)); }
