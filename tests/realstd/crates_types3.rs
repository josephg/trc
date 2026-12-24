// What rustc takes and crates of all sorts do: casts to `_`, arguments that a bound turns into references, `Deref` to a raw pointer, derives of enums with bounds.
mod union_manually_drop {
    use std::mem::*;
    union U<A: Copy> { inline: ManuallyDrop<MaybeUninit<[A; 2]>>, heap: (usize, usize) }
    impl<A: Copy> U<A> { unsafe fn im(&mut self) -> *mut A { unsafe { self.inline.as_mut_ptr() as *mut A } } }
    pub fn main() { let mut u = U { inline: ManuallyDrop::new(MaybeUninit::new([1, 2])) }; unsafe { *u.im() = 5; println!("{}", *u.im()); } }
}
mod neg_of_generic_result {
    use std::str::FromStr; struct L(String); impl L { fn p<N: FromStr>(&self) -> Result<N, N::Err> { self.0.parse() } }
    fn f(l: &L) -> Result<i32, Box<dyn std::error::Error>> { let v: i64 = -l.p()?; Ok(i32::try_from(v).map(|x| x)?) }
    pub fn main() { println!("{:?}", f(&L("5".into()))); }
}
mod cast_fn_as {
    struct It<T>(T);
    type Some1<'a, E> = std::iter::Map<std::iter::Zip<std::iter::Enumerate<std::slice::Iter<'a, E>>, std::iter::Repeat<usize>>, fn(((usize, &'a E), usize)) -> R<'a, E>>;
    struct R<'a, E>(usize, usize, &'a E);
    fn p1<E>(((i, w), r): ((usize, &E), usize)) -> R<'_, E> { R(i, r, w) }
    fn p2<E>((ri, row): (usize, &Vec<E>)) -> Some1<'_, E> { row.iter().enumerate().zip(std::iter::repeat(ri)).map(p1 as _) }
    struct ER<'a, E> { iter: std::iter::FlatMap<std::iter::Enumerate<std::slice::Iter<'a, Vec<E>>>, Some1<'a, E>, fn((usize, &'a Vec<E>)) -> Some1<'a, E>> }
    struct OE<'a, E> { iter: Some1<'a, E> }
    fn f<E>(l: &Vec<Vec<E>>) -> ER<'_, E> { let iter = l.iter().enumerate().flat_map(p2 as _); ER { iter } }
    fn g<E>(l: &Vec<Vec<E>>, a: usize) -> OE<'_, E> { let iter = l[a].iter().enumerate().zip(std::iter::repeat(a)).map(p1 as _); OE { iter } }
    pub fn main() { let v = vec![vec![1, 2], vec![3]]; for R(a, b, c) in f(&v).iter { println!("{a}{b}{c}"); } for R(a, b, c) in g(&v, 1).iter { println!("{a}{b}{c}"); } let _ = It(1).0; }
}
mod box_pin_as {
    use std::{future::Future, pin::Pin}; type BF<T> = Pin<Box<dyn Future<Output = T> + Send>>;
    trait Sv<R> { type Fu: Future; fn call(&mut self, r: R) -> Self::Fu; }
    struct MF<S, F>(S, F); impl<R, S: Sv<R>, F: FnMut(S::Fu) -> Fu, Fu: Future> Sv<R> for MF<S, F> { type Fu = Fu; fn call(&mut self, r: R) -> Fu { (self.1)(self.0.call(r)) } }
    trait Ext<R>: Sv<R> { fn map_future<F, Fu>(self, f: F) -> MF<Self, F> where Self: Sized, F: FnMut(Self::Fu) -> Fu, Fu: Future { MF(self, f) } } impl<R, T: Sv<R>> Ext<R> for T {}
    fn new<T, U, S>(inner: S) -> Box<dyn Sv<T, Fu = BF<U>> + Send> where S: Sv<T> + Send + 'static, S::Fu: Future<Output = U> + Send + 'static { let i: Box<dyn Sv<T, Fu = BF<U>> + Send> = Box::new(inner.map_future(|f: S::Fu| Box::pin(f) as _)); i }
    struct A; impl Sv<u8> for A { type Fu = std::future::Ready<u8>; fn call(&mut self, r: u8) -> Self::Fu { std::future::ready(r) } }
    pub fn main() { let mut b = new(A); let _f = b.call(1); println!("ok"); }
}
mod contains_of_a_reference_to_a_reference {
    use std::collections::*; #[derive(PartialEq, Eq, Hash, Clone, Copy, Debug)] struct Id(u8);
    pub fn main() { let h: HashSet<&Id> = [&Id(1)].into_iter().collect(); let v = vec![Id(1), Id(2)]; let r: Vec<&Id> = v.iter().filter(|p| !h.contains(*p)).collect(); println!("{r:?}");
     let mut m: HashMap<Id, u8> = HashMap::new(); m.insert(Id(1), 5); let n = &Id(1); println!("{:?}", m.get(&n)); }
}
mod self_2 {
    use std::mem::*; #[derive(Default)] struct S { a: u8, b: [u8; 2] } impl S { fn m(&mut self) { self.a += 1; } }
    union U { x: ManuallyDrop<S>, y: u8 } 
    impl U { unsafe fn f(&mut self) { unsafe { self.x.m(); self.x.a = 1; self.x.b[0] = 2; &mut self.x.b; } } }
    unsafe fn g(u: &mut U) { unsafe { u.x.m(); u.x.a = 3; } }
    unsafe fn h(u: &mut Box<U>) { unsafe { u.x.m(); u.x.a = 3; } }
    pub fn main() { }
}
mod case_p23_box {
    use std::mem::*; #[derive(Default)] struct S { a: u8, b: [u8; 2] } impl S { fn m(&mut self) { self.a += 1; } }
    union U { x: ManuallyDrop<S>, y: u8 } 
    unsafe fn h(mut u: Box<U>) { unsafe { u.x.a = 3; } }
    pub fn main() { }
}
mod case_p24_not {
    use std::str::FromStr;
    fn f(s: &str) -> Result<u8, <u8 as FromStr>::Err> { let v: u8 = !s.parse()?; Ok(v) }
    pub fn main() { println!("{:?}", f("5")); }
}
mod fn_cast_let {
    fn p(x: u8) -> u8 { x + 1 } struct S { f: fn(u8) -> u8 }
    pub fn main() { let f = p as _; let s = S { f }; println!("{}", (s.f)(1)); }
}
mod fn_cast_map_later {
    fn p(x: &u8) -> u8 { x + 1 } struct S<'a> { f: std::iter::Map<std::slice::Iter<'a, u8>, fn(&'a u8) -> u8> }
    pub fn main() { let l = [1, 2]; let i = l.iter().map(p as _); let s = S { f: i }; println!("{:?}", s.f.collect::<Vec<_>>()); }
}
mod box_trait {
    use std::fmt::Display; trait T { type O; fn c(&self) -> Self::O; } struct M<F>(F); impl<F: Fn(u8) -> R, R> T for M<F> { type O = R; fn c(&self) -> R { (self.0)(7) } }
    pub fn main() { let b: Box<dyn T<O = Box<dyn Display>>> = Box::new(M(|x: u8| Box::new(x) as _)); println!("{}", b.c()); }
}
mod box_trait_mapf {
    use std::fmt::Display; trait T { type O; fn c(&self) -> Self::O; } struct M<F>(F); impl<F: Fn(u8) -> R, R> T for M<F> { type O = R; fn c(&self) -> R { (self.0)(7) } } fn mf<F: Fn(u8) -> R, R>(f: F) -> M<F> { M(f) }
    pub fn main() { let b: Box<dyn T<O = Box<dyn Display>>> = Box::new(mf(|x: u8| Box::new(x) as _)); println!("{}", b.c()); }
}
mod box_trait_mapf_let {
    use std::fmt::Display; trait T { type O; fn c(&self) -> Self::O; } struct M<F>(F); impl<F: Fn(u8) -> R, R> T for M<F> { type O = R; fn c(&self) -> R { (self.0)(7) } } fn mf<F: Fn(u8) -> R, R>(f: F) -> M<F> { M(f) }
    pub fn main() { let m = mf(|x: u8| Box::new(x) as _); let b: Box<dyn T<O = Box<dyn Display>>> = Box::new(m); println!("{}", b.c()); }
}
mod mut_range_to_const_range {
    use std::ops::Range; unsafe fn sh(b: Range<*const u8>) -> isize { unsafe { b.end.offset_from(b.start) } }
    pub fn main() { let mut a = [1u8, 2, 3]; let p = a.as_mut_ptr(); let q = unsafe { p.add(1)..p.add(3) }; let c = p as *const u8; unsafe { println!("{} {}", sh(q.start..q.end), sh(c..p.add(2))); } }
}
mod sized_chunk {
    use std::borrow::Borrow; trait Bt { type Key; fn sk<BK>(s: &[Self], k: &BK) -> Result<usize, usize> where BK: Ord + ?Sized, Self: Sized, Self::Key: Borrow<BK>; }
    struct Node<A> { keys: Vec<A>, ch: Vec<Option<Box<Node<A>>>> }
    impl<A: Bt> Node<A> { fn lookup<BK>(&self, key: &BK) -> Option<&A> where BK: Ord + ?Sized, A::Key: Borrow<BK> { match A::sk(&self.keys, key) { Ok(i) => Some(&self.keys[i]), Err(i) => match self.ch[i] { None => None, Some(ref n) => n.lookup(key) } } } }
    impl Bt for (String, u8) { type Key = String; fn sk<BK>(s: &[Self], k: &BK) -> Result<usize, usize> where BK: Ord + ?Sized, String: Borrow<BK> { s.binary_search_by(|x| x.0.borrow().cmp(k)) } }
    pub fn main() { let n = Node { keys: vec![("a".to_string(), 1)], ch: vec![None, None] }; println!("{:?} {:?}", n.lookup("a"), n.lookup("b")); }
}
mod case_p27_c {
    trait Bt { fn sk<BK>(k: &BK) where BK: ?Sized, Self: Sized; }
    fn f<A: Bt, BK: ?Sized>(k: &BK) { A::sk(k) } pub fn main() { }
}
mod case_p27_d {
    trait Bt { fn sk<BK>(s: &[Self], k: &BK) where BK: ?Sized, Self: Sized; }
    fn f<A: Bt, BK: ?Sized>(a: &[A], k: &BK) { A::sk(a, k) } pub fn main() { }
}
mod case_p27_h {
    use std::borrow::Borrow; trait Bt { type Key; fn sk<BK>(s: &[Self], k: &BK) -> Result<u8, u8> where BK: Ord + ?Sized, Self: Sized, Self::Key: Borrow<BK>; }
    fn f<A: Bt, BK>(a: &[A], k: &BK) where BK: Ord + ?Sized, A::Key: Borrow<BK> { match A::sk(a, k) { Ok(_) => {} Err(_) => {} } } pub fn main() { }
}
mod case_p28_a {
    trait Arr { type Item; } impl<T, const N: usize> Arr for [T; N] { type Item = T; } struct SV<A: Arr>(Vec<A::Item>); impl<A: Arr> Clone for SV<A> where A::Item: Clone { fn clone(&self) -> Self { SV(self.0.clone()) } }
    type FV<T> = SV<[T; 8]>; #[derive(Clone)] struct D<T> { d: FV<T> } pub fn main() { let _ = D { d: SV(vec![1]) }.clone(); }
}
mod case_p28_b {
    trait Arr { type Item; } impl<T, const N: usize> Arr for [T; N] { type Item = T; } struct SV<A: Arr>(Vec<A::Item>); impl<A: Arr> Clone for SV<A> where A::Item: Clone { fn clone(&self) -> Self { SV(self.0.clone()) } }
    #[derive(Clone)] struct D<T> { d: SV<[T; 8]> } pub fn main() { let _ = D { d: SV(vec![1]) }.clone(); }
}
mod spec {
    use std::marker::PhantomData; trait Arr { type Item; } impl<T, const N: usize> Arr for [T; N] { type Item = T; } struct SV<A: Arr>(Vec<A::Item>); impl<A: Arr> Clone for SV<A> where A::Item: Clone { fn clone(&self) -> Self { SV(self.0.clone()) } }
    impl<A: Arr> Drop for SV<A> { fn drop(&mut self) {} } #[derive(Clone)] struct D<T> { d: SV<[T; 8]> } pub fn main() { let _ = D { d: SV(vec![1]) }.clone(); let _: PhantomData<u8>; }
}
mod case_p30_vec {
    trait Arr { type Item; } impl<T> Arr for Vec<T> { type Item = T; } struct SV<A: Arr>(Vec<A::Item>); impl<A: Arr> Clone for SV<A> where A::Item: Clone { fn clone(&self) -> Self { SV(self.0.clone()) } }
    #[derive(Clone)] struct D<T> { d: SV<Vec<T>> } pub fn main() { }
}
mod layer_intofuture {
    use std::marker::PhantomData;
    trait FO1<A> { type Output; } impl<T, A, R> FO1<A> for T where T: FnOnce(A) -> R { type Output = R; }
    struct IntoFn<T>(PhantomData<fn() -> T>); impl<A, T> FO1<A> for IntoFn<T> where A: Into<T> { type Output = T; }
    struct MapErrFn<F>(F); impl<F, T, E> FO1<Result<T, E>> for MapErrFn<F> where F: FO1<E> { type Output = Result<T, F::Output>; }
    trait Fu { type Output; } struct Map<A, F>(A, F); impl<A, F, T> Fu for Map<A, F> where A: Fu, F: FO1<A::Output, Output = T> { type Output = T; }
    struct IFu<A>(A); impl<A: TryF> Fu for IFu<A> { type Output = Result<A::Ok, A::Error>; }
    struct MapErr<A, F>(Map<IFu<A>, MapErrFn<F>>); impl<A, F> Fu for MapErr<A, F> where Map<IFu<A>, MapErrFn<F>>: Fu { type Output = <Map<IFu<A>, MapErrFn<F>> as Fu>::Output; }
    struct ErrInto<A, E>(MapErr<A, IntoFn<E>>); impl<A, E> Fu for ErrInto<A, E> where MapErr<A, IntoFn<E>>: Fu { type Output = <MapErr<A, IntoFn<E>> as Fu>::Output; }
    trait TryF: Fu { type Ok; type Error; } impl<F, T, E> TryF for F where F: ?Sized + Fu<Output = Result<T, E>> { type Ok = T; type Error = E; }
    trait Ext: TryF { fn err_into<E>(self) -> ErrInto<Self, E> where Self: Sized, Self::Error: Into<E> { todo!() } } impl<F: ?Sized + TryF> Ext for F {}
    fn m<T>() -> T { todo!() }
    pub fn main() { }
    fn f<A, E, B>(a: A) where A: Fu<Output = Result<u8, E>>, E: Into<B> { let x = a.err_into(); fn same<X: Fu<Output = Y>, Y>(x: X) -> Y { todo!() } let y = same(x); }
}
mod intofuture {
    use std::marker::PhantomData;
    trait FO1<A> { type Output; } impl<T, A, R> FO1<A> for T where T: FnOnce(A) -> R { type Output = R; }
    struct IntoFn<T>(PhantomData<fn() -> T>); impl<A, T> FO1<A> for IntoFn<T> where A: Into<T> { type Output = T; }
    struct MapErrFn<F>(F); impl<F, T, E> FO1<Result<T, E>> for MapErrFn<F> where F: FO1<E> { type Output = Result<T, F::Output>; }
    trait Fu { type Output; } struct Map<A, F>(A, F); impl<A, F, T> Fu for Map<A, F> where A: Fu, F: FO1<A::Output, Output = T> { type Output = T; }
    struct IFu<A>(A); impl<A: TryF> Fu for IFu<A> { type Output = Result<A::Ok, A::Error>; }
    struct ErrInto<A, E>(Map<IFu<A>, MapErrFn<IntoFn<E>>>); impl<A, E> Fu for ErrInto<A, E> where Map<IFu<A>, MapErrFn<IntoFn<E>>>: Fu { type Output = <Map<IFu<A>, MapErrFn<IntoFn<E>>> as Fu>::Output; }
    trait TryF: Fu { type Ok; type Error; } impl<F, T, E> TryF for F where F: ?Sized + Fu<Output = Result<T, E>> { type Ok = T; type Error = E; }
    trait Ext: TryF { fn err_into<E>(self) -> ErrInto<Self, E> where Self: Sized, Self::Error: Into<E> { todo!() } } impl<F: ?Sized + TryF> Ext for F {}
    fn m<T>() -> T { todo!() }
    pub fn main() { }
    fn f<A, E, B>(a: A) where A: Fu<Output = Result<u8, E>>, E: Into<B> { let x = a.err_into(); fn same<X: Fu<Output = Y>, Y>(x: X) -> Y { todo!() } let y = same(x); }
}
mod case_p36_g1 {
    use std::marker::PhantomData;
    trait FO1<A> { type Output; } impl<T, A, R> FO1<A> for T where T: FnOnce(A) -> R { type Output = R; }
    struct IntoFn<T>(PhantomData<fn() -> T>); impl<A, T> FO1<A> for IntoFn<T> where A: Into<T> { type Output = T; }
    struct MapErrFn<F>(F); impl<F, T, E> FO1<Result<T, E>> for MapErrFn<F> where F: FO1<E> { type Output = Result<T, F::Output>; }
    trait Fu { type Output; } struct Map<A, F>(A, F); impl<A, F, T> Fu for Map<A, F> where A: Fu, F: FO1<A::Output, Output = T> { type Output = T; }
    struct IFu<A>(A); impl<A: TryF> Fu for IFu<A> { type Output = Result<A::Ok, A::Error>; }
    struct ErrInto<A, E>(Map<IFu<A>, MapErrFn<IntoFn<E>>>); impl<A, E> Fu for ErrInto<A, E> where Map<IFu<A>, MapErrFn<IntoFn<E>>>: Fu { type Output = <Map<IFu<A>, MapErrFn<IntoFn<E>>> as Fu>::Output; }
    trait TryF: Fu { type Ok; type Error; } impl<F, T, E> TryF for F where F: ?Sized + Fu<Output = Result<T, E>> { type Ok = T; type Error = E; }
    trait Ext: TryF { fn err_into<E>(self) -> ErrInto<Self, E> where Self: Sized, Self::Error: Into<E> { todo!() } } impl<F: ?Sized + TryF> Ext for F {}
    fn m<T>() -> T { todo!() }
    pub fn main() { }
    fn same<X: Fu<Output = Y>, Y>(x: X) -> Y { todo!() } fn fo<X: FO1<Z, Output = Y>, Y, Z>(x: X, z: Z) -> Y { todo!() } fn err<X: TryF<Error = Y>, Y>(x: X) -> Y { todo!() }
    fn out<X: Fu>(x: X) -> X::Output { todo!() } fn into<X: Into<Y>, Y>(x: X) -> Y { todo!() }
    fn is<X: Fu>(x: X) {}
    fn f<A, E: Into<u16>>(a: A) where A: Fu<Output = Result<u8, E>> { is(m::<ErrInto<A, u16>>()) }
}
mod case_p36_g2 {
    use std::marker::PhantomData;
    trait FO1<A> { type Output; } impl<T, A, R> FO1<A> for T where T: FnOnce(A) -> R { type Output = R; }
    struct IntoFn<T>(PhantomData<fn() -> T>); impl<A, T> FO1<A> for IntoFn<T> where A: Into<T> { type Output = T; }
    struct MapErrFn<F>(F); impl<F, T, E> FO1<Result<T, E>> for MapErrFn<F> where F: FO1<E> { type Output = Result<T, F::Output>; }
    trait Fu { type Output; } struct Map<A, F>(A, F); impl<A, F, T> Fu for Map<A, F> where A: Fu, F: FO1<A::Output, Output = T> { type Output = T; }
    struct IFu<A>(A); impl<A: TryF> Fu for IFu<A> { type Output = Result<A::Ok, A::Error>; }
    struct ErrInto<A, E>(Map<IFu<A>, MapErrFn<IntoFn<E>>>); impl<A, E> Fu for ErrInto<A, E> where Map<IFu<A>, MapErrFn<IntoFn<E>>>: Fu { type Output = <Map<IFu<A>, MapErrFn<IntoFn<E>>> as Fu>::Output; }
    trait TryF: Fu { type Ok; type Error; } impl<F, T, E> TryF for F where F: ?Sized + Fu<Output = Result<T, E>> { type Ok = T; type Error = E; }
    trait Ext: TryF { fn err_into<E>(self) -> ErrInto<Self, E> where Self: Sized, Self::Error: Into<E> { todo!() } } impl<F: ?Sized + TryF> Ext for F {}
    fn m<T>() -> T { todo!() }
    pub fn main() { }
    fn same<X: Fu<Output = Y>, Y>(x: X) -> Y { todo!() } fn fo<X: FO1<Z, Output = Y>, Y, Z>(x: X, z: Z) -> Y { todo!() } fn err<X: TryF<Error = Y>, Y>(x: X) -> Y { todo!() }
    fn out<X: Fu>(x: X) -> X::Output { todo!() } fn into<X: Into<Y>, Y>(x: X) -> Y { todo!() }
    fn is<X: Fu>(x: X) {}
    fn f<A: Fu<Output = Result<u8, u16>>>(a: A) { is(m::<ErrInto<A, u16>>()) }
}
mod case_p36_g3 {
    use std::marker::PhantomData;
    trait FO1<A> { type Output; } impl<T, A, R> FO1<A> for T where T: FnOnce(A) -> R { type Output = R; }
    struct IntoFn<T>(PhantomData<fn() -> T>); impl<A, T> FO1<A> for IntoFn<T> where A: Into<T> { type Output = T; }
    struct MapErrFn<F>(F); impl<F, T, E> FO1<Result<T, E>> for MapErrFn<F> where F: FO1<E> { type Output = Result<T, F::Output>; }
    trait Fu { type Output; } struct Map<A, F>(A, F); impl<A, F, T> Fu for Map<A, F> where A: Fu, F: FO1<A::Output, Output = T> { type Output = T; }
    struct IFu<A>(A); impl<A: TryF> Fu for IFu<A> { type Output = Result<A::Ok, A::Error>; }
    struct ErrInto<A, E>(Map<IFu<A>, MapErrFn<IntoFn<E>>>); impl<A, E> Fu for ErrInto<A, E> where Map<IFu<A>, MapErrFn<IntoFn<E>>>: Fu { type Output = <Map<IFu<A>, MapErrFn<IntoFn<E>>> as Fu>::Output; }
    trait TryF: Fu { type Ok; type Error; } impl<F, T, E> TryF for F where F: ?Sized + Fu<Output = Result<T, E>> { type Ok = T; type Error = E; }
    trait Ext: TryF { fn err_into<E>(self) -> ErrInto<Self, E> where Self: Sized, Self::Error: Into<E> { todo!() } } impl<F: ?Sized + TryF> Ext for F {}
    fn m<T>() -> T { todo!() }
    pub fn main() { }
    fn same<X: Fu<Output = Y>, Y>(x: X) -> Y { todo!() } fn fo<X: FO1<Z, Output = Y>, Y, Z>(x: X, z: Z) -> Y { todo!() } fn err<X: TryF<Error = Y>, Y>(x: X) -> Y { todo!() }
    fn out<X: Fu>(x: X) -> X::Output { todo!() } fn into<X: Into<Y>, Y>(x: X) -> Y { todo!() }
    fn is<X: Fu>(x: X) {}
    fn f<E: Into<u16>>() { is(m::<ErrInto<A1<E>, u16>>()) } struct A1<E>(E); impl<E> Fu for A1<E> { type Output = Result<u8, E>; }
}
mod petgraph {
    pub trait GraphBase { type EdgeId: Copy + PartialEq; type NodeId: Copy + PartialEq; }
    #[derive(Clone, Copy, Default)]
    enum Label<G: GraphBase> { #[default] None, Start, Vertex(G::NodeId), Edge(G::EdgeId, [G::NodeId; 2]) }
    impl GraphBase for u8 { type EdgeId = u8; type NodeId = u16; }
    fn d<G: GraphBase>() -> Label<G> { Label::default() }
    pub fn main() { match d::<u8>() { Label::None => println!("n"), _ => {} } }
}
mod yaml {
    use std::ptr::addr_of_mut; use std::ops::Deref; use std::ptr::NonNull;
    mod o { use super::*; pub struct Owned<T> { ptr: NonNull<T> } pub struct InitPtr<T> { pub ptr: *mut T }
    impl<T> Owned<T> { pub fn new(t: T) -> Self { Owned { ptr: NonNull::from(Box::leak(Box::new(t))) } } }
    impl<T> Deref for Owned<T> { type Target = InitPtr<T>; fn deref(&self) -> &InitPtr<T> { unsafe { &*(self as *const Self as *const InitPtr<T>) } } } }
    struct P { sys: u8 }
    pub fn main() { let owned = o::Owned::new(P { sys: 3 }); unsafe { let e = addr_of_mut!((*owned.ptr).sys); *e = 4; println!("{}", (*owned.ptr).sys); } }
}
mod ring {
    macro_rules! item { ($a:ident $n:ident { $i:item }) => { #[$a = concat!("ab", "s")] $i } }
    macro_rules! pre { { $( $(#[$m:meta])* $v:vis fn $n:ident ($($p:ident : $t:ty),* $(,)?) $(-> $r:ty)?; )+ } => { extern "C" { $( item! { link_name $n { $(#[$m])* $v fn $n ( $($p : $t),* ) $(-> $r)?; } } )+ } } }
    macro_rules! call { ($n:ident, $e:expr) => {{ pre! { fn $n(a: i32) -> i32; } $n($e) }} }
    pub fn main() { println!("{}", unsafe { call!(foo, -4) }); }
}
mod ring2 {
    macro_rules! item { ($a:ident $n:ident { $i:item }) => { #[$a = concat!("ab", "s")] $i } }
    macro_rules! pre { { $( $(#[$m:meta])* $v:vis fn $n:ident ($($p:ident : $t:ty),* $(,)?) $(-> $r:ty)?; )+ } => { extern "C" { $( item! { link_name $n { $(#[$m])* $v fn $n ( $($p : $t),* ) $(-> $r)?; } } )+ } } }
    pre! { fn foo(a: i32) -> i32; }
    pub fn main() { println!("{}", unsafe { foo(-4) }); }
}
mod derive {
    pub trait G { type E: Copy; type D: Default; }
    #[derive(Default)] enum L<T: G> { #[default] None, S(T::E) }
    #[derive(Default)] struct M<T: G> { a: T::D }
    #[derive(Default)] enum N<T: G> where T: Copy { #[default] None, S(T::E) }
    #[derive(Default)] enum O<T> { #[default] None, S(T) }
    impl G for u8 { type E = u8; type D = u8; } struct Z;
    pub fn main() { let l: L<u8> = Default::default(); let _: O<Z> = Default::default(); let _: N<u8> = Default::default(); let m: M<u8> = Default::default(); println!("{} {}", matches!(l, L::None), m.a); }
}
mod case_q3_y1 {
    use std::rc::Rc; struct P { sys: u8 } struct Q { ptr: *mut P }
    pub fn main() { let mut p = P { sys: 1 }; let q = Rc::new(Q { ptr: &mut p }); unsafe { *std::ptr::addr_of_mut!((*q.ptr).sys) = 4; } }
}
mod case_q3_y2 {
    use std::rc::Rc; struct P { sys: u8 } struct Q { ptr: *mut P }
    pub fn main() { let mut p = P { sys: 1 }; let q = Rc::new(Q { ptr: &mut p }); unsafe { let r = &mut (*q.ptr).sys; *r += 1; } }
}
mod case_q3_y3 {
    use std::rc::Rc; struct P { sys: u8 } struct Q { ptr: *mut P }
    pub fn main() { let mut p = P { sys: 1 }; let q = Rc::new(Q { ptr: &mut p }); unsafe { (*q.ptr).sys += 1; } }
}
mod case_q3_y4 {
    use std::rc::Rc; struct P { sys: u8 } struct Q { ptr: *mut P }
    pub fn main() { let mut p = P { sys: 1 }; let q = Rc::new(Q { ptr: &mut p }); unsafe { let r = &mut *q.ptr; r.sys += 1; } }
}
mod case_q3_y5 {
    use std::rc::Rc; struct P { sys: u8 } struct Q { ptr: *mut P }
    pub fn main() { let mut p = P { sys: 1 }; let q = Rc::new(Q { ptr: &mut p }); unsafe { let r = &raw mut *q.ptr; let r = &raw mut (*q.ptr).sys; } }
}
mod case_q3_y6 {
    use std::rc::Rc; struct P { sys: u8 } struct Q { ptr: *mut P }
    pub fn main() { let mut p = P { sys: 1 }; let q = Rc::new(Q { ptr: &mut p }); unsafe { let r = &raw mut *q.ptr; } }
}
mod case_q4_z1 {
    use std::ops::Deref; struct P { sys: u8 } struct Q { ptr: *mut P } struct B(Q); impl Deref for B { type Target = Q; fn deref(&self) -> &Q { &self.0 } }
    pub fn main() { let mut p = P { sys: 1 }; let q = B(Q { ptr: &mut p }); unsafe { (*q.ptr).sys += 1; } }
}
mod case_q5_adj {
    fn p<E>((i, r): (usize, &Vec<E>)) -> std::iter::Zip<std::iter::Enumerate<std::slice::Iter<'_, E>>, std::iter::Repeat<usize>> { r.iter().enumerate().zip(std::iter::repeat(i)) }
    type I<'a, E> = std::iter::FlatMap<std::iter::Enumerate<std::slice::Iter<'a, Vec<E>>>, std::iter::Zip<std::iter::Enumerate<std::slice::Iter<'a, E>>, std::iter::Repeat<usize>>, fn((usize, &'a Vec<E>)) -> std::iter::Zip<std::iter::Enumerate<std::slice::Iter<'a, E>>, std::iter::Repeat<usize>>>;
    struct R<'a, E> { iter: I<'a, E> }
    fn e<E>(v: &Vec<Vec<E>>) -> R<'_, E> { let iter = v.iter().enumerate().flat_map(p as _); R { iter } }
    pub fn main() { println!("{}", e(&vec![vec![1, 2], vec![3]]).iter.count()); }
}
fn main() {
    union_manually_drop::main();
    neg_of_generic_result::main();
    cast_fn_as::main();
    box_pin_as::main();
    contains_of_a_reference_to_a_reference::main();
    self_2::main();
    case_p23_box::main();
    case_p24_not::main();
    fn_cast_let::main();
    fn_cast_map_later::main();
    box_trait::main();
    box_trait_mapf::main();
    box_trait_mapf_let::main();
    mut_range_to_const_range::main();
    sized_chunk::main();
    case_p27_c::main();
    case_p27_d::main();
    case_p27_h::main();
    case_p28_a::main();
    case_p28_b::main();
    spec::main();
    case_p30_vec::main();
    layer_intofuture::main();
    intofuture::main();
    case_p36_g1::main();
    case_p36_g2::main();
    case_p36_g3::main();
    petgraph::main();
    yaml::main();
    ring::main();
    ring2::main();
    derive::main();
    case_q3_y1::main();
    case_q3_y2::main();
    case_q3_y3::main();
    case_q3_y4::main();
    case_q3_y5::main();
    case_q3_y6::main();
    case_q4_z1::main();
    case_q5_adj::main();
}
