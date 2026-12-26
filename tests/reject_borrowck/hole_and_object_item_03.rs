// lifetime
use std::fmt::Debug;
trait Tr { type Of; }
impl Tr for u8 { type Of = &'static str; }
impl<'a> Tr for &'a u8 { type Of = &'a str; }
type Al<T> = Option<<T as Tr>::Of>;
struct Ac<'a, T>(&'a u8, T);
fn h<'a, 'b>(x: &'a u8, y: &'b str) { let z: Ac<'b, _> = Ac(x, y); } //~ ERROR
fn main() {}
