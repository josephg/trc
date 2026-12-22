// Traits with `impl Trait` in results, provided fns and generic users in one crate, impls in another.
//@ a.rs
// `impl Trait` in the results of fns of traits.
pub trait Show { fn show(&self) -> i64; fn twice(&self) -> i64 { self.show() * 2 } }
impl Show for i32 { fn show(&self) -> i64 { *self as i64 } }
impl Show for (u8, i32) { fn show(&self) -> i64 { self.0 as i64 * 100 + self.1 as i64 } }
impl Show for &str { fn show(&self) -> i64 { self.len() as i64 } }
pub struct D(pub i32); pub static mut DROPS: i32 = 0;
impl Drop for D { fn drop(&mut self) { unsafe { DROPS += self.0; } } }
impl Show for D { fn show(&self) -> i64 { -(self.0 as i64) } }
pub fn drops() -> i32 { unsafe { DROPS } }

pub trait Shape {
    fn area(&self) -> impl Show;
    // Provided, with a type of its own for each `Self`.
    fn name(&self) -> impl Show { "shape" }
    fn both(&self) -> (impl Show, impl Show + Copy) { (self.area(), 7) }
    fn with<T: Show + Copy>(&self, t: T) -> impl Show { let a = self.area().show(); (t.show() as u8, a as i32) }
    fn new(n: i32) -> impl Shape where Self: Sized;
}
pub fn all<S: Shape>(s: &S) -> i64 { let (a, b) = s.both(); let c = b; s.area().show() + s.name().twice() * 10 + a.show() * 1000 + b.show() + c.show() + s.with(3).show() * 1_000_000 + S::new(4).area().show() * 1_000_000_000 }

// Within a constraint, in recursion, and with other associated types.
pub trait Src { type Item; fn next(&mut self) -> Option<Self::Item>; }
pub struct Up(pub i32, pub i32); impl Src for Up { type Item = i32; fn next(&mut self) -> Option<i32> { if self.0 < self.1 { self.0 += 1; Some(self.0) } else { None } } }
pub struct Map<S, F>(pub S, pub F); impl<S: Src, B, F: Fn(S::Item) -> B> Src for Map<S, F> { type Item = B; fn next(&mut self) -> Option<B> { match self.0.next() { Some(x) => Some((self.1)(x)), None => None } } }
pub trait Coll {
    type Of;
    fn iter(&self) -> impl Src<Item = Self::Of> + '_;
    fn shown<'a>(&'a self) -> impl Src<Item = impl Show> + use<'a, Self>;
    fn sum(&self) -> i64 { let mut n = 0; let mut i = self.shown(); while let Some(x) = i.next() { n += x.show(); } n }
    fn count(&self) -> impl Fn(i64) -> i64 { let mut n = 0; let mut i = self.iter(); while let Some(_) = i.next() { n += 1; } move |k| n * k }
}
pub fn total<C: Coll>(c: C) -> i64 { let f = c.count(); f(100) + c.sum() }

// Auto traits of what is behind it, asked for by the trait and by a user.
pub trait Job { fn run(&self) -> impl Fn() -> i32 + Send + 'static; }
pub struct J(pub i32); impl Job for J { fn run(&self) -> impl Fn() -> i32 + Send + 'static { let n = self.0; move || n + 1 } }
pub fn send<T: Send>(t: T) -> T { t }
pub trait Arr<const N: usize> { fn arr<const M: usize>(&self) -> impl PartialEq<[[u8; N]; M]>; }
impl<const N: usize> Arr<N> for [u8; N] { fn arr<const M: usize>(&self) -> impl PartialEq<[[u8; N]; M]> { [*self; M] } }
pub trait Anon { fn take(&self, x: impl Show, y: impl Show) -> impl Show; }
impl Anon for i32 { fn take(&self, x: impl Show, y: impl Show) -> impl Show { (x.show() as u8, y.show() as i32 + self) } }
//@ main.rs: a io
use a::*;
struct Sq(i32); struct Dr(i32); struct Gen<T>(T);
impl Shape for Sq { fn area(&self) -> impl Show { self.0 * self.0 } fn new(n: i32) -> impl Shape { Sq(n) } }
// The type itself instead of `impl`: those who know the impl see it.
impl Shape for Dr { fn area(&self) -> D { D(self.0) } fn name(&self) -> impl Show { 5 } fn new(n: i32) -> Sq { Sq(n + 1) } }
impl<T: Show + Copy> Shape for Gen<T> {
    fn area(&self) -> impl Show { (1u8, self.0.show() as i32) }
    fn with<U: Show + Copy>(&self, u: U) -> impl Show { (self.0.show() as u8, u.show() as i32) }
    fn both(&self) -> (T, impl Show + Copy) { (self.0, 1) }
    fn new(n: i32) -> impl Shape { Gen(n) }
}
struct R(i32);
impl Coll for R { type Of = i32; fn iter(&self) -> impl Src<Item = i32> + '_ { Map(Up(0, self.0), |x| x * 2) } fn shown<'a>(&'a self) -> impl Src<Item = impl Show> + use<'a> { Map(self.iter(), |x| (1u8, x)) } }
struct Q; impl Coll for Q { type Of = D; fn iter(&self) -> impl Src<Item = D> { Map(Up(0, 3), |x| D(x)) } fn shown(&self) -> Map<Up, fn(i32) -> D> { fn mk(n: i32) -> D { D(n * 10) } Map(Up(0, 2), mk) } }
fn main() {
    assert!(all(&Sq(3)) == 9 + 100 + 9000 + 14 + 309_000_000 + 16_000_000_000);
    assert!(all(&Dr(3)) == -3 + 100 - 3000 + 14 + 297_000_000 + 25_000_000_000 && drops() == 9);
    assert!(all(&Gen(2)) == 102 + 100 + 2000 + 2 + 203_000_000 + 104_000_000_000);
    { let d: D = Dr(20).area(); assert!(d.0 == 20 && Dr::new(1).0 == 2); } assert!(drops() == 29);
    assert!(total(R(4)) == 400 + 420 && total(Q) == 300 - 30 && drops() == 29 + 6 + 30);
    assert!(send(J(1).run())() == 2 && [1u8, 2].arr::<3>() == [[1, 2]; 3] && 5.take(1, (2u8, 3)).show() == 308);
    io::s("ok\n");
}
//@ expected
ok
