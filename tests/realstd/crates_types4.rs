#![allow(warnings)]
// What crates of the registry do: ring, rustls, hashbrown, petgraph, primeorder, icu_properties.
mod q6_ring {
    macro_rules! nv { () => { concat!(env!("PATH_X_", "no"), "_core_") } }
    macro_rules! core_nv { () => { concat!("ab", "s", "") } }
    macro_rules! prefix { () => { concat!(core_nv!(), "") } }
    macro_rules! item { ($a:ident $n:ident { $i:item }) => { #[$a = concat!(prefix!(), "")] $i } }
    macro_rules! pre { { $( $(#[$m:meta])* $v:vis fn $n:ident ($($p:ident : $t:ty),* $(,)?) $(-> $r:ty)?; )+ } => { extern "C" { $( item! { link_name $n { $(#[$m])* $v fn $n ( $($p : $t),* ) $(-> $r)?; } } )+ } } }
    macro_rules! call { ($n:ident, $e:expr) => {{ pre! { fn $n(a: i32) -> i32; } $n($e) }} }
    pub fn main() { println!("{}", unsafe { call!(foo, -4) }); }
}
mod q6_ring3 {
    macro_rules! item { ($a:ident $n:ident { $i:item }) => { #[$a = concat!("derust_ring3_", stringify!($n))] $i } }
    macro_rules! pre { { $v:vis fn $n:ident () $b:block } => { item! { export_name $n { $v extern "C" fn $n () $b } } } }
    pre! { fn foo() {} }
    pub fn main() { foo(); }
}
mod q7_let {
    mod h { pub struct O([u8; 9]); impl O { pub fn l(&self) -> u8 { self.0[0] } } pub trait C { fn finish(self: Box<Self>) -> O; } pub struct D(pub u8); impl C for D { fn finish(self: Box<Self>) -> O { O([self.0; 9]) } } }
    struct H { ctx: Box<dyn h::C> }
    impl H { fn i(self) -> u8 { let o = self.ctx.finish(); o.l() } }
    pub fn main() { println!("{}", H { ctx: Box::new(h::D(1)) }.i()); }
}
mod q7_let2 {
    mod h { pub trait C { fn finish(self: Box<Self>) -> u8; } pub struct D(pub u8); impl C for D { fn finish(self: Box<Self>) -> u8 { self.0 } } }
    struct H { ctx: Box<dyn h::C> }
    impl H { fn i(self) -> u8 { let o = self.ctx.finish(); o } }
    pub fn main() { println!("{}", H { ctx: Box::new(h::D(1)) }.i()); }
}
mod q7_packed {
    #[repr(C, packed)] pub struct P(u8, u32, String);
    struct Set<T, S>(Vec<T>, S);
    struct I<'a, T, S> { iter: std::slice::Iter<'a, T>, other: &'a Set<T, S> }
    impl<'a, T: PartialEq, S> Iterator for I<'a, T, S> { type Item = &'a T;
     fn next(&mut self) -> Option<&'a T> { self.iter.next() }
     fn fold<B, F>(self, init: B, mut f: F) -> B where Self: Sized, F: FnMut(B, Self::Item) -> B {
      self.iter.fold(init, |acc, elt| { if self.other.0.contains(elt) { f(acc, elt) } else { acc } }) } }
    pub fn main() { let w = Set(vec![2, 3], 1); println!("{}", I { iter: [1, 2, 3].iter(), other: &w }.fold(0, |a, b| a + b));
     let p = P(1, 2, String::new()); let f = move || { let c = p.0; let d = p.1; c as u32 + d }; println!("{}", f()); }
}
mod q8_a {
    macro_rules! item { ($i:item) => { $i } }
    macro_rules! pre { { $b:block } => { item! { fn foo() $b } } }
    pre! { {} }
    pub fn main() { foo(); }
}
mod q8_b {
    macro_rules! item { ($i:item) => { #[inline] $i } }
    macro_rules! pre { { $b:block } => { item! { fn foo() $b } } }
    pre! { { println!("x"); } }
    pub fn main() { foo(); }
}
mod q8_c {
    macro_rules! item { ($a:ident $i:item) => { #[$a = concat!("derust_q8_", "c")] $i } }
    macro_rules! pre { { $b:block } => { item! { export_name fn foo() $b } } }
    pre! { {} }
    pub fn main() { foo(); }
}
mod q8_d {
    macro_rules! item { ($a:ident $i:item) => { #[$a = "derust_q8_d"] $i } }
    macro_rules! pre { { $b:block } => { item! { export_name fn foo() $b } } }
    pre! { {} }
    pub fn main() { foo(); }
}
mod q9_auto {
    trait Field: Sized + Copy + Send + Sync + std::fmt::Debug + Eq + 'static { }
    trait PF: Field { type Repr: Copy + Send + Sync + 'static; }
    trait Curve: Sized + Copy + Send + Sync + 'static { type Uint; }
    trait Arith: Curve { type Aff: 'static + Copy + Send + Sync; type Proj: From<Self::Aff> + Copy + Send + Sync + 'static; type Scalar: PF; }
    type FB<C> = [<C as Curve>::Uint; 1];
    trait Params: Curve + Arith + Arith<Aff = Aff<Self>> + Arith<Proj = Proj<Self>> { type FE: PF<Repr = FB<Self>>; }
    #[derive(Clone, Copy, Debug)] struct Aff<C: Params> { x: C::FE, i: u8 }
    #[derive(Clone, Copy, Debug)] struct Proj<C: Params> { x: C::FE, i: u8 }
    trait PCA: Copy + Sized + Send + Sync + 'static { type S: PF; }
    impl<C> PCA for Aff<C> where C: Params { type S = C::Scalar; }
    impl<C: Params> From<Aff<C>> for Proj<C> { fn from(a: Aff<C>) -> Self { Proj { x: a.x, i: a.i } } }
    impl Field for u8 {} impl PF for u8 { type Repr = [u64; 1]; }
    #[derive(Clone, Copy, Debug)] struct P; impl Curve for P { type Uint = u64; } impl Arith for P { type Aff = Aff<P>; type Proj = Proj<P>; type Scalar = u8; } impl Params for P { type FE = u8; }
    fn f<T: PCA>(_: T) -> usize { size_of::<T::S>() }
    pub fn main() { println!("{}", f(Aff::<P> { x: 1, i: 2 })); }
}
mod q9_yoke {
    use std::marker::PhantomData;
    unsafe trait Yokeable<'a>: 'static { type Output: 'a; }
    trait DDM { type DataStruct: for<'a> Yokeable<'a>; }
    struct Yoke<Y: for<'a> Yokeable<'a>, C> { y: Y, c: C }
    struct Payload<M: DDM>(Inner<M>);
    enum Inner<M: DDM> { Y(Yoke<M::DataStruct, Option<u8>>), S(&'static M::DataStruct) }
    impl<M> Clone for Payload<M> where M: DDM, for<'a> <M::DataStruct as Yokeable<'a>>::Output: Clone { fn clone(&self) -> Self { Self(self.0.clone()) } }
    impl<M> Clone for Inner<M> where M: DDM, for<'a> <M::DataStruct as Yokeable<'a>>::Output: Clone { fn clone(&self) -> Self { match self { Inner::S(s) => Inner::S(*s), Inner::Y(_) => panic!() } } }
    struct Erased<D>(PhantomData<D>) where D: for<'a> Yokeable<'a>;
    impl<D: for<'a> Yokeable<'a>> DDM for Erased<D> { type DataStruct = D; }
    trait TV: Copy + Eq + 'static {} impl TV for u8 {}
    #[derive(Clone, Debug)] struct Trie<'t, T: TV>(&'t [T]);
    #[derive(Clone, Debug)] enum PM<'d, T: TV> { T(Trie<'d, T>) }
    unsafe impl<'a, T: TV> Yokeable<'a> for PM<'static, T> { type Output = PM<'a, T>; }
    #[derive(Clone)] struct Data<T: TV> { d: Payload<Erased<PM<'static, T>>> }
    static S: PM<'static, u8> = PM::T(Trie(&[1, 2]));
    pub fn main() { let d = Data { d: Payload(Inner::S(&S)) }; let e = d.clone(); if let Inner::S(PM::T(t)) = &e.d.0 { println!("{:?}", t); } }
}
mod q9_petgraph {
    use std::fmt::Debug;
    trait Ix: Copy + Default + Debug + 'static { fn new(x: usize) -> Self; fn index(&self) -> usize; }
    impl Ix for u32 { fn new(x: usize) -> u32 { x as u32 } fn index(&self) -> usize { *self as usize } }
    struct W<E, I> { s: I, w: E }
    struct EI<I> { from: I, si: usize }
    struct ER<'a, E, I> { id: EI<I>, edge: &'a W<E, I> }
    type Some_<'a, E, I> = std::iter::Map<std::iter::Zip<std::iter::Enumerate<std::slice::Iter<'a, W<E, I>>>, std::iter::Repeat<I>>, fn(((usize, &'a W<E, I>), I)) -> ER<'a, E, I>>;
    struct ERs<'a, E, I> where I: Ix { iter: std::iter::FlatMap<std::iter::Enumerate<std::slice::Iter<'a, Vec<W<E, I>>>>, Some_<'a, E, I>, fn((usize, &'a Vec<W<E, I>>)) -> Some_<'a, E, I>> }
    struct Out<'a, E, I> where I: Ix { iter: Some_<'a, E, I> }
    struct List<E, I = u32> { suc: Vec<Vec<W<E, I>>> }
    fn proj1<E, I: Ix>(((si, edge), from): ((usize, &W<E, I>), I)) -> ER<'_, E, I> { let id = EI { from, si }; ER { id, edge } }
    fn proj2<E, I: Ix>((ri, row): (usize, &Vec<W<E, I>>)) -> Some_<'_, E, I> { row.iter().enumerate().zip(std::iter::repeat(I::new(ri))).map(proj1 as _) }
    trait IER: Copy { type R; type Rs; fn refs(self) -> Self::Rs; fn edges(self, a: usize) -> Self::R; }
    impl<'a, I: Ix, E> IER for &'a List<E, I> { type Rs = ERs<'a, E, I>; type R = Out<'a, E, I>;
     fn refs(self) -> Self::Rs { let iter = self.suc.iter().enumerate().flat_map(proj2 as _); ERs { iter } }
     fn edges(self, a: usize) -> Self::R { let iter = self.suc[a].iter().enumerate().zip(std::iter::repeat(I::new(a))).map(proj1 as _); Out { iter } } }
    pub fn main() { let l = List { suc: vec![vec![W { s: 1u32, w: 'a' }], vec![W { s: 0, w: 'b' }]] };
     for r in (&l).refs().iter { println!("{:?} {} {:?} {}", r.id.from, r.id.si, r.edge.s.index(), r.edge.w); } println!("{}", (&l).edges(1).iter.count()); }
}
mod q11_y3 {
    use std::marker::PhantomData;
    trait Y<'a>: 'static { type O: 'a; }
    trait DD { type S: for<'a> Y<'a>; }
    struct P<M>(M);
    impl<M> Clone for P<M> where M: DD, for<'a> <M::S as Y<'a>>::O: Clone { fn clone(&self) -> Self { panic!() } }
    struct Er<D>(PhantomData<D>); impl<D: for<'a> Y<'a>> DD for Er<D> { type S = D; }
    trait TV: Copy + 'static {} impl TV for u8 {}
    #[derive(Clone, Debug)] struct Trie<'t, T: TV>(&'t [T]);
    impl<'a, T: TV> Y<'a> for Trie<'static, T> { type O = Trie<'a, T>; }
    #[derive(Clone)] struct D<T: TV> { d: P<Er<Trie<'static, T>>> }
    pub fn main() { println!("1"); }
}
mod q12_y5 {
    trait Y { type O; } trait DD { type S: Y; }
    struct P<M>(M);
    impl<M> Clone for P<M> where M: DD, <M::S as Y>::O: Clone { fn clone(&self) -> Self { panic!() } }
    struct Er<D>(D); impl<D: Y> DD for Er<D> { type S = D; }
    impl<T> Y for Vec<T> { type O = T; }
    #[derive(Clone)] struct D<T: Copy> { d: P<Er<Vec<T>>> }
    pub fn main() { println!("1"); }
}
mod q12_y7 {
    trait Y { type O; } trait DD { type S: Y; }
    struct P<M>(M);
    impl<M> Clone for P<M> where M: DD, <M::S as Y>::O: Clone { fn clone(&self) -> Self { panic!() } }
    struct Er<D>(D); impl<D: Y> DD for Er<D> { type S = D; }
    impl<T> Y for Vec<T> { type O = T; }
    #[derive(Clone)] struct D<T: Clone> { d: P<Er<Vec<T>>> }
    pub fn main() { println!("1"); }
}
mod q14_t1 {
    use std::iter::*;
    trait Ix: Copy { fn new(i: usize) -> Self; } impl Ix for u8 { fn new(i: usize) -> u8 { i as u8 } }
    fn q<E, I: Ix>(e: (&E, I)) -> &E { e.0 }
    type S<'a, E, I> = Map<Zip<std::slice::Iter<'a, E>, Repeat<I>>, fn((&'a E, I)) -> &'a E>;
    struct A<'a, E, I> { iter: S<'a, E, I> }
    fn r<E, I: Ix>(v: &Vec<E>, a: I) -> A<'_, E, I> { let iter = v.iter().zip(repeat(a)).map(q as _); A { iter } }
    pub fn main() { println!("{}", r(&vec![1u8, 2], 1u8).iter.count()); }
}
mod q15_chain {
    pub fn main() { let r = vec![1, 2, 3].into_iter()
        .filter(|a| *a != 0).map(|x| (x, 1)).filter(|a| a.0 != 0).map(|x| x.0 + x.1)
        .filter(|a| *a != 0).map(|x| (x, 1)).filter(|a| a.0 != 0).map(|x| x.0 + x.1)
        .filter(|a| *a != 0).map(|x| (x, 1)).filter(|a| a.0 != 0).map(|x| x.0 + x.1)
        .filter(|a| *a != 0).map(|x| (x, 1)).filter(|a| a.0 != 0).map(|x| x.0 + x.1)
        .filter(|a| *a != 0).map(|x| (x, 1)).filter(|a| a.0 != 0).map(|x| x.0 + x.1)
        .filter(|a| *a != 0).map(|x| (x, 1)).filter(|a| a.0 != 0).map(|x| x.0 + x.1)
        .filter(|a| *a != 0).map(|x| (x, 1)).filter(|a| a.0 != 0).map(|x| x.0 + x.1)
        .filter(|a| *a != 0).map(|x| (x, 1)).filter(|a| a.0 != 0).map(|x| x.0 + x.1)
        .filter(|a| *a != 0).map(|x| (x, 1)).filter(|a| a.0 != 0).map(|x| x.0 + x.1)
        .collect::<Vec<_>>(); println!("{r:?}"); }
}
mod q16_m1 {
    #[derive(Clone)] struct A<I, T, F, const L: usize> { inner: std::iter::FlatMap<I, [T; L], F>, r: usize }
    pub fn main() { let a = A { inner: [1u8, 2].into_iter().flat_map(|x| [x, x]), r: 1 }; println!("{:?}", a.clone().inner.collect::<Vec<_>>()); }
}
mod q16_m2 {
    struct W<U: IntoIterator>(U::IntoIter); impl<U: IntoIterator<IntoIter: Clone>> Clone for W<U> { fn clone(&self) -> Self { W(self.0.clone()) } }
    #[derive(Clone)] struct A<T, const L: usize> { i: W<[T; L]> }
    pub fn main() { println!("{:?}", A { i: W([1, 2].into_iter()) }.clone().i.0.collect::<Vec<_>>()); }
}
mod q16_m3 {
    struct W<U: IntoIterator>(U::IntoIter); impl<U: IntoIterator<IntoIter: Clone>> Clone for W<U> { fn clone(&self) -> Self { W(self.0.clone()) } }
    #[derive(Clone)] struct A<T> { i: W<Vec<T>> }
    pub fn main() { println!("{:?}", A { i: W(vec![1, 2].into_iter()) }.clone().i.0.collect::<Vec<_>>()); }
}
mod q16_m4 {
    struct W<U>(U); impl<U: Copy + IntoIterator> Clone for W<U> where U::IntoIter: Clone { fn clone(&self) -> Self { W(self.0) } }
    #[derive(Clone)] struct A<T: Copy> { i: W<[T; 2]> }
    pub fn main() { println!("{:?}", A { i: W([1, 2]) }.clone().i.0); }
}
mod q16_i1 {
    trait Ule: Copy + 'static {} trait AsUle: Copy { type U: Ule; } impl Ule for u8 {} impl AsUle for u8 { type U = u8; }
    trait TV: Copy + AsUle + 'static {} impl TV for u8 {}
    #[derive(Debug)] struct Trie<'t, T: TV>(&'t [T], T::U);
    impl<'t, T: TV> Clone for Trie<'t, T> where T::U: Clone { fn clone(&self) -> Self { Trie(self.0, self.1) } }
    #[derive(Clone)] enum PM<'t, T: TV> { A(Trie<'t, T>) }
    pub fn main() { let PM::A(t) = PM::A(Trie(&[1u8], 2)).clone(); println!("{:?}", t.0); }
}
mod q17_w5 {
    trait Arb: Sized { type P: Default; } impl Arb for u8 { type P = u16; }
    type SF<A> = <A as Arb>::P; type M<A, B> = Option<(SF<A>, fn(A) -> B)>;
    impl Arb for String { type P = M<Vec<u8>, Self>; }
    impl<A: Arb> Arb for Vec<A> { type P = (A::P, u8); }
    pub fn main() { println!("{:?} {}", <String as Arb>::P::default().is_none(), size_of::<<String as Arb>::P>()); }
}
mod q17_w6 {
    trait Arb: Sized { type P: Default; } impl Arb for u8 { type P = u16; }
    type SF<A> = <A as Arb>::P;
    impl<A> Arb for (A,) { type P = SF<Vec<u8>>; }
    impl<A: Arb> Arb for Vec<A> { type P = SF<A>; }
    impl Arb for u32 { type P = SF<String>; } impl Arb for String { type P = SF<(u8,)>; }
    pub fn main() { println!("{:?}", <u32 as Arb>::P::default()); }
}
fn main() {
    q6_ring::main();
    q6_ring3::main();
    q7_let::main();
    q7_let2::main();
    q7_packed::main();
    q8_a::main();
    q8_b::main();
    q8_c::main();
    q8_d::main();
    q9_auto::main();
    q9_yoke::main();
    q9_petgraph::main();
    q11_y3::main();
    q12_y5::main();
    q12_y7::main();
    q14_t1::main();
    q15_chain::main();
    q16_m1::main();
    q16_m2::main();
    q16_m3::main();
    q16_m4::main();
    q16_i1::main();
    q17_w5::main();
    q17_w6::main();
}
