// The type of `N` names `Bar`, whose own constant has a type that names `Foo`.
trait Foo<const N: dyn Bar<2>> {}
trait Bar<const M: dyn Foo<2>> {}
fn main() {}
