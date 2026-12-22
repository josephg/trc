#![feature(const_trait_impl, derive_const, const_cmp, const_clone, const_default)]
// Lifetimes, constness and bounds on associated types in one list; derives in constants of types with niches.
const trait Area<'a>: 'a + Sized { type Item: 'a; fn area(&self) -> u32; fn item(&'a self) -> &'a Self::Item; }
struct Sq<'a>(&'a u32);
const impl<'a> Area<'a> for Sq<'a> { type Item = u32; fn area(&self) -> u32 { *self.0 * *self.0 } fn item(&'a self) -> &'a u32 { self.0 } }
const fn one<'a, T: 'a + [const] Area<'a, Item: Copy>>(t: &T) -> u32 { t.area() }
fn all<'x, T>(t: &'x T) -> u32 where T: for<'b> Area<'b, Item: Copy + Into<u32> + 'b> + 'x { let v = *t.item(); v.into() + t.area() }
fn pick<'a, I: Iterator<Item: Into<u64> + Copy + 'a> + 'a>(i: I) -> u64 { let mut s = 0; for x in i { s += x.into(); } s }
struct Own(u32);
const impl<'a> Area<'a> for Own { type Item = u32; fn area(&self) -> u32 { self.0 } fn item(&'a self) -> &'a u32 { &self.0 } }
#[derive_const(PartialEq, Clone, Default)] #[derive(Debug, Copy)] enum N { #[default] A, B(bool), C(Option<bool>) }
#[derive_const(PartialEq, Clone)] #[derive(Debug, Copy)] struct R<'a> { r: Option<&'a u8>, n: Option<char>, k: N, w: u32 }
static X: u8 = 7;
const NINE: u32 = one(&Sq(&3));
const SAME: bool = N::B(true) == N::B(true) && N::C(None) != N::C(Some(false)) && N::default() == N::A;
const COPY: N = N::C(Some(true)).clone();
fn main() {
    assert!(NINE == 9 && SAME && COPY == N::C(Some(true)));
    assert_eq!(all(&Own(4)), 8);
    assert_eq!(pick([1u8, 2].into_iter()), 3);
    let r = R { r: Some(&X), n: Some('c'), k: N::B(false), w: 1 };
    let s = R { n: None, ..r };
    assert!(r == r.clone() && r != s && s.n.is_none() && r.k != N::A && r.w == 1);
    assert_eq!((size_of::<N>(), size_of::<Option<&u8>>()), (size_of::<N>(), size_of::<usize>()));
}
