// lifetime
use std::fmt::Debug;
trait Tr { type Of; }
impl Tr for u8 { type Of = &'static str; }
impl<'a> Tr for &'a u8 { type Of = &'a str; }
type Al<T> = Option<<T as Tr>::Of>;
struct Ac<'a, T>(&'a u8, T);
fn j<'a>(x: &'a u8, y: &'a str) { let f = |z: Ac<'static, _>| { let _w: &'a str = z.1; }; f(Ac(x, y)) } //~ ERROR
fn main() {}
