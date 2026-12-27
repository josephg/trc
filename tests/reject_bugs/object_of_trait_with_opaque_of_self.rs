#![feature(type_alias_impl_trait)]
type Hidden<T: ?Sized> = impl Copy;
trait Gives<T> {}
trait Named: Gives<Hidden<Self>> {}
#[define_opaque(Hidden)]
fn hidden<T: ?Sized>(x: &T) -> Hidden<T> {
    size_of_val(x)
}
fn name(_: &dyn Named) {} //~ ERROR
fn main() {}
