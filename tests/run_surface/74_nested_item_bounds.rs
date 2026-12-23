// What a trait says of an associated type of its own associated type holds for whatever has the trait.
trait It { type Item; fn next(&mut self) -> Option<Self::Item>; }
trait Foo where Self::Iter: It, <Self::Iter as It>::Item: Bar { type Iter; fn iter() -> Self::Iter; }
trait Bar { fn bar(&self) -> u32; } impl Bar for u8 { fn bar(&self) -> u32 { *self as u32 * 2 } }
fn x<T: Foo>() -> u32 { T::iter().next().unwrap().bar() }
fn y<T: Foo<Iter = J>, J: It>(mut j: J) -> u32 where J::Item: Bar { j.next().unwrap().bar() }
trait Tr where Self::A: It, <Self::A as It>::Item: Clone { type A; }
fn foo2<T: Tr>(x: &<T::A as It>::Item) -> <T::A as It>::Item { x.clone() }
trait Deep where Self::B: Tr<A = Self::C>, Self::C: It, <<Self::B as Tr>::A as It>::Item: Clone { type B; type C; }
struct I(u8); impl It for I { type Item = u8; fn next(&mut self) -> Option<u8> { self.0 += 1; Some(self.0) } }
struct S; impl Foo for S { type Iter = I; fn iter() -> I { I(4) } } impl Tr for S { type A = I; } impl Deep for u8 { type B = S; type C = I; }
fn main() { assert!(x::<S>() == 10 && y::<S, I>(I(1)) == 4 && foo2::<S>(&7) == 7); }
