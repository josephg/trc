use std::fmt::Debug;
trait Tr { type Of; }
impl Tr for u8 { type Of = &'static str; }
impl<'a> Tr for &'a u8 { type Of = &'a str; }
type Al<T> = Option<<T as Tr>::Of>;
struct Ac<'a, T>(&'a u8, T);
trait Lt<'x, U> { type Of; }
impl<'x, 'y, U: 'x> Lt<'x, &'y u8> for Option<U> { type Of = (&'x U, &'y u8); }
type Bl<'z, A, B> = Vec<<Option<A> as Lt<'z, B>>::Of>;
fn a() -> Al<u8> { Some("a") }
fn b(x: Al<u8>) -> Option<&'static str> { x }
fn c<'a>(x: Al<&'a u8>) -> Option<&'a str> { x }
fn e<'a>(x: &'a u8, y: &'a str) { let z: Ac<'a, _> = Ac(x, y); let _w: &'a str = z.1; }
fn f<'a, 'b>(x: &'a u8, y: &'b str) -> &'b str { let z: Ac<'a, _> = Ac(x, y); z.1 }
fn i<'a>(x: &'a u8, y: &'a str) { let f = |z: Ac<'a, _>| { let _w: &'a str = z.1; }; f(Ac(x, y)) }
fn k(x: &u8) -> Box<dyn Iterator<Item = impl Debug + '_> + '_> { Box::new(std::iter::once(x)) }
fn o<'a, 'b>(x: Bl<'a, u16, &'b u8>) -> Vec<(&'a u16, &'b u8)> { x }
fn q<'a, 'b>(x: Al<&'a u8>, y: Al<&'b u8>) -> (Al<&'b u8>, Al<&'a u8>) { (y, x) }
fn s<'a>(x: Al<&'a u8>, z: &'a u8) -> Option<&'a str> { let y: Al<&'a u8> = x; let _k = |t: Ac<'a, _>| { let _: u8 = t.1; }; _k(Ac(z, 1)); y }
fn main() {}
