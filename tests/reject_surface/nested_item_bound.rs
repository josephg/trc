trait It { type Item; }
trait Foo where Self::Iter: It, <Self::Iter as It>::Item: Bar { type Iter; }
trait Bar {} struct I; impl It for I { type Item = u16; }
struct S; impl Foo for S { type Iter = I; }
fn main() {}
