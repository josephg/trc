//@ a.rs
pub trait Lend { type Item<'a> where Self: 'a; fn next<'a>(&'a mut self) -> Option<Self::Item<'a>>; }
pub trait Fam { type Of<T>: Get<T>; fn mk<T>(t: T) -> Self::Of<T>; }
pub trait Get<T> { fn get(self) -> T; }
pub struct Bx<T>(T, u8); impl<T> Get<T> for Bx<T> { fn get(self) -> T { self.0 } }
pub struct F; impl Fam for F { type Of<T> = Bx<T>; fn mk<T>(t: T) -> Bx<T> { Bx(t, 1) } }
pub fn both<X: Fam>() -> (u8, char) { (X::mk(4u8).get(), X::mk('x').get()) }
//@ main.rs: a io
use a::*;
struct W(Vec3, usize); type Vec3 = [u8; 3];
impl Lend for W { type Item<'a> = &'a mut u8; fn next<'a>(&'a mut self) -> Option<&'a mut u8> { self.1 += 1; self.0.get_mut(self.1 - 1) } }
struct G; struct P<T>(u64, T); impl<T> Get<T> for P<T> { fn get(self) -> T { self.1 } }
impl Fam for G { type Of<U> = P<U>; fn mk<U>(t: U) -> P<U> { P(0, t) } }
fn main() {
    let mut w = W([1, 2, 3], 0); while let Some(x) = w.next() { *x += 1; }
    assert!(w.0 == [2, 3, 4] && both::<F>() == (4, 'x') && both::<G>() == (4, 'x'));
    let y: <F as Fam>::Of<i32> = F::mk(5); io::n(y.get() as i64);
}
//@ expected
5
