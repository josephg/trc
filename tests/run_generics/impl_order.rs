// An impl whose `where` names a type of a trait that is asked of the parameter, next to others that do not have it.
use std::ops::{Add, DerefMut}; use std::convert::Infallible;
pub struct Core { s: u32 }
pub trait TryRng { type Error; fn t(&mut self) -> Result<u32, Self::Error>; }
pub trait Rng: TryRng<Error = Infallible> { fn n(&mut self) -> u32; }
impl<R: DerefMut> TryRng for R where R::Target: TryRng { type Error = <R::Target as TryRng>::Error; fn t(&mut self) -> Result<u32, Self::Error> { self.deref_mut().t() } }
impl<R: TryRng<Error = Infallible>> Rng for R { fn n(&mut self) -> u32 { match self.t() { Ok(x) => x, Err(e) => match e {} } } }
impl TryRng for Core { type Error = Infallible; fn t(&mut self) -> Result<u32, Self::Error> { self.s += 1; Ok(self.s) } }
// Numbers of 128 bits are those that a literal can be, too.
#[derive(Debug, PartialEq, PartialOrd, Clone, Copy)] struct I(i128);
impl I { const ONE: I = I(1); }
impl PartialEq<i128> for I { fn eq(&self, o: &i128) -> bool { self.0 == *o } }
impl PartialEq<I> for i128 { fn eq(&self, o: &I) -> bool { o.0 == *self } }
impl PartialOrd<I> for i128 { fn partial_cmp(&self, o: &I) -> Option<std::cmp::Ordering> { self.partial_cmp(&o.0) } }
impl Add<I> for i128 { type Output = I; fn add(self, o: I) -> I { I(self + o.0) } }
impl Add<&I> for i128 { type Output = I; fn add(self, o: &I) -> I { I(self + o.0) } }
impl Add<i128> for I { type Output = I; fn add(self, o: i128) -> I { I(self.0 + o) } }
// Two enums without fields, each with its own order, and one between them.
#[derive(PartialEq, PartialOrd, Debug, Clone, Copy)] enum L { A = 1, B } #[derive(PartialEq, PartialOrd, Debug, Clone, Copy)] enum F { O, A, B }
impl PartialEq<F> for L { fn eq(&self, o: &F) -> bool { *self as usize == *o as usize } }
impl PartialOrd<F> for L { fn partial_cmp(&self, o: &F) -> Option<std::cmp::Ordering> { (*self as usize).partial_cmp(&(*o as usize)) } }
const M: F = F::A; fn m() -> F { F::B }
fn main() {
    let mut c = Core { s: 1 }; println!("{}", c.n()); println!("{}", (&mut c).n()); let d = &mut c; println!("{}", d.n());
    let mut b = Box::new(Core { s: 7 }); println!("{}", b.n());
    assert_eq!(I(42), 42); assert_eq!(42, I(42)); assert!(0 < I::ONE && 1 == I::ONE);
    let a = 1 + I::ONE; let b = I::ONE + 1; println!("{a:?} {b:?} {:?}", 3 + &I::ONE);
    let l = L::B; if l <= M && l <= m() { println!("a"); } else { println!("b"); }
    if L::A <= M && L::A <= m() { println!("c"); }
    println!("{} {} {} {}", l == F::B, L::A != F::B, l == M, F::O == M); assert_eq!(l, F::B); println!("{}", l == L::B);
}
