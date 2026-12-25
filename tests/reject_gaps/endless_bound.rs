//! Bounds of impls that ask for ever larger types.
trait A {}
impl<T> A for T where Box<T>: A {} //~ ERROR overflow evaluating the requirement
// Here another bound ends it, or the types get smaller.
trait D {}
impl<T: Copy> D for T where Box<T>: D {}
trait E {}
impl E for u8 {}
impl<T> E for Box<T> where T: E {}
impl<T> E for Vec<T> where Box<T>: E {}
fn needs<T: E>(_: T) {}
fn main() { needs(vec![Box::new(1u8)]); }
