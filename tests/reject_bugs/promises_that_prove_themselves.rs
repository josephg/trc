// A bound of the impl implies the trait that it is of: that does not say that its associated types have what the trait asks of them.
trait E { type S: Copy; }
trait B: E { type A; }
impl<T: B> E for T { type S = <T as B>::A; } //~ ERROR
trait E2 { type S: Copy; }
trait B2: E2 {}
impl<T: B2> E2 for T { type S = Vec<T>; } //~ ERROR
trait E3 { type S: Iterator<Item = u8>; }
trait B3: E3 { type A: Iterator; }
impl<T: B3> E3 for T { type S = <T as B3>::A; } //~ ERROR
trait E4<X> { type S: Into<X>; }
trait Mid: E4<u8> {}
trait B4: Mid { type A; }
impl<T: B4> E4<u8> for T { type S = <T as B4>::A; } //~ ERROR
trait E5 { type S<U: Clone>: Copy; }
trait B5: E5 { type A; }
impl<T: B5> E5 for T { type S<U: Clone> = (<T as B5>::A, u8); } //~ ERROR
fn main() {}
