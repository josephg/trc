use std::fmt::{Debug,Display};
use std::ops::Deref;
struct B<I>(I);
impl<I> B<I> { fn n(&self) -> u8 { 1 } }
fn a() { let v = [1, 2, 3]; let w = |i: B<_>| { i.n(); }; w(B(v.iter())); }
fn b() { let v = [1, 2, 3]; let w: B<_> = B(v.iter()); w.n(); }
fn c<I: Iterator<Item = impl AsRef<[u8]>>>(i: I) -> usize { i.map(|x| x.as_ref().len()).sum() }
fn d(l: &Box<dyn Deref<Target = [u8]> + Send>) -> &[u8] { l.deref() }
fn e(c: bool) -> &'static &'static () { if c { print!("a"); } &&() }
fn f() { let x: Box<dyn Iterator<Item = u8>> = Box::new([1u8].into_iter()); let mut y = x; y.next(); }
fn g() -> Box<dyn Iterator<Item = impl Into<u64> + Debug>> { Box::new([1u32, 2].into_iter()) }
fn h(x: impl Display, t: Vec<impl Debug>) -> String { t.into_iter().map(|t| format!("{x}{:?}", t)).collect() }
fn main() {}
