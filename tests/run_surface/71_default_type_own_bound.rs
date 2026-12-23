// The bounds of a `default type` may name the associated type itself.
#![feature(specialization)] #![allow(incomplete_features, dead_code)]
#[derive(PartialEq)] enum Never {}
trait Foo { type Assoc: PartialEq; } impl<T> Foo for T { default type Assoc = Never; }
trait Trait1 { type Selection: PartialEq; } trait Trait2: PartialEq<Self> {} impl<T: Trait2> Trait1 for T { default type Selection = T; }
fn main() {}
