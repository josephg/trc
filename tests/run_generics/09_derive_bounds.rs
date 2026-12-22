// Derived impls of types whose parameters have bounds, and with associated types in fields.
extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: u64) { if n >= 10 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn p(n: u64) { num(n); unsafe { putchar(10); } }
trait Src { type Out; const K: u64; fn get(&self) -> Self::Out; }
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
struct S(u32);
impl Src for S { type Out = u32; const K: u64 = 7; fn get(&self) -> u32 { self.0 } }
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
struct A<I: Src> { it: I, last: I::Out }
#[derive(Clone, Copy, PartialEq, PartialOrd)]
struct B<I> where I: Src<Out = u32> { it: I, two: Option<I::Out> }
#[derive(PartialEq, Clone)]
enum C<I: Iterator> where I::Item: Clone { None, Some(I::Item), Both(I, I::Item) }
struct H(u64);
impl core::hash::Hasher for H { fn finish(&self) -> u64 { self.0 } fn write(&mut self, b: &[u8]) { for x in b { self.0 = (self.0 ^ *x as u64) << 1 | self.0 >> 63; } } }
fn eq<T: PartialEq>(a: &T, b: &T) -> bool { *a == *b }
fn main() {
    let a = A { it: S(3), last: 4 };
    let b = A { it: S(3), last: 5 };
    p(eq(&a, &b) as u64); p((a < b) as u64); p(eq(&a, &a.clone()) as u64); p((A::<S>::default().last == 0) as u64);
    let h = |a: &A<S>| { let mut h = H(1); core::hash::Hash::hash(a, &mut h); core::hash::Hasher::finish(&h) }; p((h(&a) == h(&a.clone())) as u64); p((h(&a) == h(&b)) as u64);
    let x = B { it: S(1), two: Some(2) }; let y = x;
    p(eq(&x, &y) as u64); p(y.it.get() as u64 + S::K);
    let c: C<core::ops::Range<i32>> = C::Some(1); p((c == C::Both(0..1, 2)) as u64); p(eq(&c, &c.clone()) as u64); p((c == C::None) as u64);
}
