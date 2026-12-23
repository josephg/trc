// What `where` says of an associated type comes before what the trait says of it, traits that name each other in the bounds of their types, and `Self::Type { .. }`.
use std::{fmt::Debug, ops::*};
#[derive(Debug, Clone, Copy, PartialEq)] enum Kind { A, B }
fn join<P, R>(a: P, b: R) -> Box<[Kind]> where P: IntoIterator, R: IntoIterator, <P as IntoIterator>::IntoIter: Iterator<Item = Kind> + ExactSizeIterator, R::IntoIter: Iterator<Item = Kind> {
    let mut a = a.into_iter(); if a.len() > 5 { return Box::new([]); }
    if let Some(Kind::B) = a.next() { return Box::new([Kind::B]); }
    let mut l = a.collect::<Vec<_>>(); l.extend(b.into_iter()); l.into()
}
trait Number: Copy + Debug {} impl Number for u8 {}
trait Set: Copy { type Factor: Number; }
trait Plus<R, O = Self>: Add<R, Output = O> {} impl<T: Add<R, Output = O>, R, O> Plus<R, O> for T {}
trait Point: Set + Plus<<Self as Point>::Flat> { type Flat: Flat<Full = Self, By = Self::Factor> + Mul<Self::Factor, Output = Self>; fn flat(&self) -> Self::Flat; }
trait Flat: Copy + Debug + Neg<Output = Self> + Mul<<Self as Flat>::By, Output = <Self as Flat>::Full> + for<'r> Mul<&'r <Self as Flat>::By, Output = <Self as Flat>::Full> { type By: Number; type Full: Point<Flat = Self, Factor = Self::By>; fn full(&self) -> Self::Full; }
#[derive(Debug, Clone, Copy)] struct P(i32); #[derive(Debug, Clone, Copy)] struct Q(i32);
impl Set for P { type Factor = u8; } impl Add<Q> for P { type Output = P; fn add(self, o: Q) -> P { P(self.0 + o.0) } }
impl Neg for Q { type Output = Q; fn neg(self) -> Q { Q(-self.0) } } impl Mul<u8> for Q { type Output = P; fn mul(self, o: u8) -> P { P(self.0 * o as i32) } } impl<'r> Mul<&'r u8> for Q { type Output = P; fn mul(self, o: &u8) -> P { self * *o } }
impl Point for P { type Flat = Q; fn flat(&self) -> Q { Q(self.0) } } impl Flat for Q { type By = u8; type Full = P; fn full(&self) -> P { P(self.0) } }
fn both<A: Flat>(a: A, s: A::By) -> A::Full { let c = a * s; let d = a * &s; (-c.flat()).full() + d.flat() + a }
struct Span { from: usize, to: usize }
impl Add<usize> for Span { type Output = Self; fn add(self, n: usize) -> Self::Output { Self::Output { from: self.from + n, to: self.to + n } } }
impl Add<Span> for usize { type Output = Span; fn add(self, s: Span) -> Self::Output { Self::Output { from: self + s.from, to: self + s.to } } }
fn main() {
    println!("{:?} {:?}", join([Kind::A, Kind::B], vec![Kind::A]), join(vec![Kind::B], None));
    println!("{:?}", both(Q(7), 3));
    let s = 2 + (Span { from: 1, to: 2 } + 3); println!("{} {}", s.from, s.to);
}
