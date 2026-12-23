// What `dyn` says its associated types are: that must meet the trait's bounds only where the type is used as the trait.
trait X { type Y: Clone; fn m(&self) -> u8 { 1 } }
trait Z { type Y; fn m(&self) -> u8 { 2 } }
trait W { type Y: ?Sized; fn y(&self) -> &Self::Y; }
trait S: X { fn s(&self) -> u8 { self.m() + 2 } }
trait R { type Y: To<Self::V>; type V; fn r(&self) -> Self::Y; }
trait To<T> { fn to(self) -> T; }
impl To<u8> for u16 { fn to(self) -> u8 { self as u8 } }
struct N;
impl X for N { type Y = u8; } impl S for N {} impl W for N { type Y = str; fn y(&self) -> &str { "abc" } }
impl R for N { type Y = u16; type V = u8; fn r(&self) -> u16 { 258 } }
fn none(x: Option<&dyn X<Y = N>>, y: Option<&dyn Z<Y = str>>) -> bool { x.is_none() && y.is_none() }
fn f<T: X + ?Sized>(t: &T) -> u8 { let y: Option<T::Y> = None; if y.clone().is_none() { t.m() } else { 0 } }
fn g<U: Clone>(x: &dyn S<Y = U>) -> u8 { f(x) + x.s() }
fn h<T: R + ?Sized>(t: &T) -> T::V { t.r().to() }
fn main() {
    let w: &dyn W<Y = str> = &N; let r: &dyn R<Y = u16, V = u8> = &N;
    assert!(none(None, None) && g(&N) == 4 && f::<dyn X<Y = u8>>(&N) == 1 && w.y().len() == 3 && h(r) == 2);
}
