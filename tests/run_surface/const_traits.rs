#![feature(impl_restriction, const_trait_impl, const_ops, const_cmp, const_convert, const_default, const_clone, const_destruct, derive_const)]
// Traits whose fns run in constants.
use std::ops::{Add, Deref, Neg};
const trait Area { fn area(&self) -> u32; fn twice(&self) -> u32 { self.area() * 2 } }
#[derive(Clone, Copy)] struct Sq(u32);
struct Run(u32);
const impl Area for Sq { fn area(&self) -> u32 { self.0 * self.0 } }
impl Area for Run { fn area(&self) -> u32 { self.0 } }
const fn sum<A: [const] Area, B: [const] Area>(a: &A, b: &B) -> u32 { a.twice() + b.area() }
const fn made<T: const Default>() -> T { const { T::default() } }
const SUM: u32 = sum(&Sq(3), &Sq(4));
struct N(u8);
const impl Add for N { type Output = N; fn add(self, o: N) -> N { N(self.0 * 10 + o.0) } }
const impl Neg for N { type Output = u8; fn neg(self) -> u8 { self.0 + 100 } }
const impl Deref for N { type Target = u8; fn deref(&self) -> &u8 { &self.0 } }
const impl PartialEq for N { fn eq(&self, o: &N) -> bool { self.0 == o.0 } }
const impl From<u8> for N { fn from(x: u8) -> N { N(x) } }
const impl Default for N { fn default() -> N { N(42) } }
const impl N { fn plain(x: u8) -> N { N(x) } pub fn get(&self) -> u8 { self.0 } }
const ADD: N = N(1) + N(2);
const NEG: u8 = -(N(1) + N(2));
const AT: u8 = *N(7);
const SAME: bool = N(1) + N(2) == N(12);
const INTO: N = 8u8.into();
const ZERO: (u32, bool) = Default::default();
static PLAIN: u8 = N::plain(4).get();
impl(crate) const unsafe trait Raw {}
const unsafe impl Raw for N {}
pub const trait Sub: [const] Area + const Raw {}
fn any(x: impl const Area) -> u32 { x.area() }
#[derive_const(PartialEq, Default)] #[derive(Clone, Copy)] struct D { a: u8, b: u32 }
const EQ: bool = D { a: 1, b: 2 } == D { a: 1, b: 2 };
const DEF: D = D::default();
fn main() {
    const trait Here { fn f(&self) -> u8; }
    const impl Here for u8 { fn f(&self) -> u8 { *self + 1 } }
    const F: u8 = 4u8.f();
    assert!(SUM == 34 && sum(&Run(3), &Sq(1)) == 7 && any(Sq(2)) == 4);
    assert!(ADD.0 == 12 && NEG == 112 && AT == 7 && SAME && INTO.0 == 8 && ZERO.0 == 0 && !ZERO.1 && PLAIN == 4 && F == 5);
    assert!(made::<N>().0 == 42 && EQ && DEF.a == 0 && DEF.b == 0);
}
