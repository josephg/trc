// `Self` of an impl of a type one of whose parameters is by default an associated type of another, as ndarray's `ArrayBase`.
use std::ptr::NonNull;
unsafe trait Raw: Sized { type Elem; }
unsafe trait Owned: Raw { fn new(v: Vec<Self::Elem>) -> Self; }
struct O<A>(Vec<A>); struct V<'a, A>(&'a A);
unsafe impl<A> Raw for O<A> { type Elem = A; }
unsafe impl<'a, A> Raw for V<'a, A> { type Elem = A; }
unsafe impl<A> Owned for O<A> { fn new(v: Vec<A>) -> Self { O(v) } }
struct Parts<A, D> { p: NonNull<A>, d: D }
struct Base<S, D, A = <S as Raw>::Elem> where S: Raw<Elem = A> { data: S, parts: Parts<A, D> }
impl<A, S> Base<S, u8> where S: Raw<Elem = A> { unsafe fn ptr(data: S, p: NonNull<A>) -> Self { let b = Base { data, parts: Parts { p, d: 1 } }; b } }
impl<A, S, D> Base<S, D> where S: Raw<Elem = A> { unsafe fn dim<E>(self, d: E) -> Base<S, E> { Base { data: self.data, parts: Parts { p: self.parts.p, d } } } }
impl<S, A> Base<S, u8> where S: Owned<Elem = A> {
    fn from_vec(mut v: Vec<A>) -> Self { let p = NonNull::new(v.as_mut_ptr()).unwrap(); unsafe { Base::ptr(S::new(v), p) } }
    fn lin(a: A) -> Self { Self::from(vec![a]) }
    fn it(a: A) -> Self { Self::from_vec(vec![a]) }
}
impl<S, A> From<Vec<A>> for Base<S, u8> where S: Owned<Elem = A> { fn from(v: Vec<A>) -> Self { Self::from_vec(v) } }
impl<'a, A, D> Base<V<'a, A>, D> { unsafe fn make(p: NonNull<A>, a: &'a A, d: D) -> Self { Base::ptr(V(a), p).dim(d) } unsafe fn make_(p: *mut A, a: &'a A, d: D) -> Self { Self::make(NonNull::new_unchecked(p), a, d) } }
type Arr<A, D> = Base<O<A>, D>;
impl<A, D> Base<O<A>, D> { fn empty(d: D) -> Self { unsafe { Base::ptr(O(vec![]), NonNull::dangling()).dim(d) } } fn again(&mut self, d: D) -> Self { std::mem::replace(self, Self::empty(d)) } }
fn main() {
    let a: Arr<i32, u8> = Base::lin(5); let b = Arr::<i64, u8>::it(6);
    println!("{} {} {}", a.data.0.len(), unsafe { *b.parts.p.as_ref() }, b.parts.d);
    let mut x = 7i32; let y = 8; let c = unsafe { Base::<V<i32>, u16>::make_(&mut x, &y, 3) }; println!("{} {}", c.data.0, c.parts.d);
    let mut e = Arr::<u8, u32>::empty(4); println!("{} {}", e.again(9).parts.d, e.parts.d);
}
