// An object may say again what the trait's own bounds tell of a trait above it: it is the same type.
trait Bar { type Out; fn n(&self) -> Self::Out; } trait Foo: Bar<Out = u8> {}
struct S; impl Bar for S { type Out = u8; fn n(&self) -> u8 { 4 } } impl Foo for S {}
fn w(x: &dyn Foo<Out = u8>) -> u8 { let y: &dyn Foo = x; y.n() }
fn main() { println!("{}", w(&S)); }
