// lifetime
use std::fmt::Debug;
trait Tr { type Of; }
impl Tr for u8 { type Of = &'static str; }
impl<'a> Tr for &'a u8 { type Of = &'a str; }
type Al<T> = Option<<T as Tr>::Of>;
struct Ac<'a, T>(&'a u8, T);
fn d<'a>(x: Al<&'a u8>) -> Option<&'static str> { x } //~ ERROR
fn main() {}
