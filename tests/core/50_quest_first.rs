// `F::Output` where `?Sized` comes before the bound that has it.
trait Fu { type Output; fn poll(&mut self) -> Self::Output; }
impl<F: ?Sized + Fu + Unpin> Fu for &mut F { type Output = F::Output; fn poll(&mut self) -> Self::Output { F::poll(&mut **self) } }
struct One; impl Fu for One { type Output = u8; fn poll(&mut self) -> u8 { 1 } }
fn twice<T>(t: &mut T) -> (T::Output, T::Output) where T: ?Sized + Fu { (t.poll(), t.poll()) }
fn main() { let mut o = One; let mut r = &mut o; if twice(&mut r) != (1, 1) || (&mut r).poll() != 1 { panic!() } }
