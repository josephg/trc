#![feature(associated_type_defaults)]
// The default itself must keep the bounds.
trait Foo { type Out: Copy = String; }
fn main() {}
