// lifetime
use std::fmt::Debug;
trait Tr { type Of; }
impl Tr for u8 { type Of = &'static str; }
impl<'a> Tr for &'a u8 { type Of = &'a str; }
type Al<T> = Option<<T as Tr>::Of>;
struct Ac<'a, T>(&'a u8, T);
fn m(x: &u8) -> Box<dyn Iterator<Item = impl Debug + 'static> + '_> { Box::new(std::iter::once(x)) } //~ ERROR
fn main() {}
