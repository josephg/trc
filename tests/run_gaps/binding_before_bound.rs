// What follows from `T: Foo<Iter = J>` needs `J: It`, which stands behind it, whatever `It` has for bounds.
trait It { type Item: Copy; fn next(&mut self) -> Self::Item; }
trait Bar { fn bar(&self) -> u32; }
impl Bar for u8 { fn bar(&self) -> u32 { *self as u32 * 2 } }
trait Foo where Self::Iter: It, <Self::Iter as It>::Item: Bar { type Iter; }
fn list<T: Foo<Iter = J>, J: It>(mut j: J) -> u32 where J::Item: Bar { j.next().bar() }
fn clause<T, J>(mut j: J) -> u32 where T: Foo<Iter = J>, J: It<Item = u8> { let x = j.next(); (x as u32) + x.bar() }
struct I(u8);
impl It for I { type Item = u8; fn next(&mut self) -> u8 { self.0 += 1; self.0 } }
struct S;
impl Foo for S { type Iter = I; }
fn main() { println!("{} {}", list::<S, I>(I(1)), clause::<S, I>(I(4))); }
