extern "C" { fn exit(c: i32) -> !; }
trait Op where Self::Output: Copy + Into2<Y = u8>, Self::Output: Clone { type Output; type Z: Clone; }
trait Into2 { type Y; fn go(&self) -> Self::Y; }
impl Into2 for u16 { type Y = u8; fn go(&self) -> u8 { *self as u8 + 1 } }
struct A; impl Op for A { type Output = u16; type Z = u8; }
fn dup<T: Op>(x: T::Output) -> (T::Output, T::Output, u8) { let y = x; (x, y, x.go()) }
fn main() { let r = dup::<A>(7); unsafe { exit((r.0 + r.1 + r.2 as u16) as i32) } }
