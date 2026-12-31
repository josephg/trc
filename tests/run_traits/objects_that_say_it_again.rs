// An object may say again what the trait's own bounds tell of a trait above it: it is the same type.
use by_item::Http as _;
trait Bar { type Out; fn n(&self) -> Self::Out; } trait Foo: Bar<Out = u8> {}
struct S; impl Bar for S { type Out = u8; fn n(&self) -> u8 { 4 } } impl Foo for S {}
fn w(x: &dyn Foo<Out = u8>) -> u8 { let y: &dyn Foo = x; y.n() }
fn main() { println!("{} {}", w(&S), by_item().n()); }
mod by_item {
    pub trait Service { type S; }
    pub trait Framing { type F; }
    impl Framing for () { type F = u16; }
    pub trait Http<F: Framing>: Service<S = F::F> { fn n(&self) -> F::F; }
    pub struct S;
    impl Service for S { type S = u16; }
    impl Http<()> for S { fn n(&self) -> u16 { 7 } }
    pub type Boxed = Box<dyn Http<(), S = u16>>;
    pub fn same<F: Framing>(b: Box<dyn Http<F>>) -> Box<dyn Http<F, S = F::F>> { b }
}
fn by_item() -> by_item::Boxed { by_item::same(Box::new(by_item::S)) }
