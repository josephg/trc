// What `dyn Fn(&'a T)`, `for<'a> A<'a>` and the traits above say of how long a type lives, and what a closure knows stays in it.
#![allow(warnings)]
mod params {
    pub struct Pa<'a, I, O> { m: Box<dyn Fn(&'a [I], usize) -> Result<(O, usize), String> + 'a> } impl<'a, I, O> Pa<'a, I, O> { fn new<P>(p: P) -> Self where P: Fn(&'a [I], usize) -> Result<(O, usize), String> + 'a { Pa { m: Box::new(p) } }
      pub fn conv<U, E, F>(self, f: F) -> Pa<'a, I, U> where F: Fn(O) -> Result<U, E> + 'a, E: std::fmt::Debug, O: 'a, U: 'a { Pa::new(move |i: &'a [I], s: usize| (self.m)(i, s).and_then(|(r, p)| match f(r) { Ok(o) => Ok((o, p)), Err(e) => Err(format!("{:?}", e)) })) } }
    pub trait Rd<'r> {} pub struct Pem<'i>(&'i [u8]); impl<'i> Rd<'static> for Pem<'i> {} pub trait De<'a>: Sized + 'a { type Error: From<Er> + 'static; fn decode<R: Rd<'a>>(r: &mut R) -> Result<Self, Self::Error>; } pub struct Er; pub trait DeO: for<'a> De<'a> {} impl<T> DeO for T where T: for<'a> De<'a> {}
    pub trait DePem: DeO { fn from(p: impl AsRef<[u8]>) -> Result<Self, <Self as De<'static>>::Error>; } impl<T: DeO + for<'a> De<'a, Error = Er>> DePem for T { fn from(p: impl AsRef<[u8]>) -> Result<T, Er> { let mut r = Pem(p.as_ref()); T::decode(&mut r) } }
}
mod par2 {
    pub struct Pa<'a, I, O> { m: Box<dyn Fn(&'a [I], usize) -> Result<(O, usize), String> + 'a> }
    impl<'a, I, O> Pa<'a, I, O> { fn new<P>(p: P) -> Self where P: Fn(&'a [I], usize) -> Result<(O, usize), String> + 'a { Pa { m: Box::new(p) } }
      pub fn a<U, F>(self, f: F) -> Pa<'a, I, U> where F: Fn(O) -> U + 'a, O: 'a, U: 'a {
        Pa::new(move |i: &'a [I], s: usize| (self.m)(i, s).map(|(r, p)| (f(r), p))) }
      pub fn b<U, E, F>(self, f: F) -> Pa<'a, I, U> where F: Fn(O) -> Result<U, E> + 'a, O: 'a, U: 'a {
        Pa::new(move |i: &'a [I], s: usize| (self.m)(i, s).map(|(r, p)| (f(r).ok().unwrap(), p))) }
      pub fn c<U, E, F>(self, f: F) -> Pa<'a, I, U> where F: Fn(O) -> Result<U, E> + 'a, E: 'a, O: 'a, U: 'a {
        Pa::new(move |i: &'a [I], s: usize| (self.m)(i, s).map(|(r, p)| (f(r).ok().unwrap(), p))) }
    }
    fn f_of<O, X, F: Fn(O) -> X>(f: F) -> impl Fn(O) { move |o| { f(o); } }
    pub fn e<'a, U, E, F>(f: F) -> Box<dyn Fn() + 'a> where F: Fn() -> Result<U, E> + 'a {
        Box::new(move || { f(); }) }
    pub fn g<'a, U, F>(f: F) -> Box<dyn Fn() + 'a> where F: Fn() -> U + 'a {
        Box::new(move || { let x: U = f(); }) }
    pub trait Rd<'r> {} pub trait De<'a>: Sized + 'a { fn dec<R: Rd<'a>>(r: &mut R) -> Self; } pub struct Pem; impl Rd<'static> for Pem {}
    pub fn h<T: for<'a> De<'a>>() -> T { T::dec(&mut Pem) }
    fn need<T: 'static>() {}
    pub trait DeO: for<'a> De<'a> {}
    pub fn i<T: DeO>() -> T { need::<T>(); T::dec(&mut Pem) }
    pub trait Val: Clone + 'static { type It<'b>: Iterator<Item = u32> + 'b where Self: 'b; fn kv<'b>(&'b self) -> Self::It<'b>; }
    pub trait Dt { type V<'b>: Vl; } pub trait Vl: Clone { fn kv(self) -> Box<dyn Iterator<Item = (Self, Self)>>; }
    type Xs<'a, T> = Box<dyn Iterator<Item = T> + 'a>;
    fn rec<'a, T: Clone + 'a>(v: T, f: &'a dyn Fn(T) -> Xs<'a, T>) -> Xs<'a, T> { f(v) }
}
mod above {
    pub trait De<'a>: Sized + 'a {} pub trait Ch<'a>: De<'a> {} pub trait R<'r> { fn dec<T: De<'r>>(&mut self) -> T; }
    impl<'a, T: Ch<'a>> De<'a> for Option<T> {}
    pub fn a<'a, P: Ch<'a>, X: R<'a>>(x: &mut X) -> Option<P> { x.dec() }
    pub type Pair<'a> = (&'a str, &'a str); pub fn b(s: &str) { let p: Pair<'_> = (s, s); let q: Vec<Pair<'_>> = vec![p]; let f = |x: Pair<'_>| -> usize { x.0.len() }; f(p); }
    pub type On<T> = (T, T); pub fn c(s: &str) { let p: On<&str> = (s, "a"); let v = Vec::<On<&str>>::new(); drop(p); }
}
mod frozen {
    use std::marker::PhantomData; use std::any::TypeId;
    pub trait Sv<'v>: 'v + Sized {} pub trait Send_<'v> {} pub trait Asb<'v>: Sv<'v> + Send_<'v> {} pub trait Fr { type Frozen; }
    pub trait Cv<'v>: Sv<'v> + Fr where <Self as Fr>::Frozen: Sv<'static> {}
    pub trait Av<'v>: Sized + 'v { type S: Sv<'v>; } pub struct Simple<T>(PhantomData<T>); pub struct Cx<T>(PhantomData<T>);
    impl<'v, T: Asb<'v>> Av<'v> for Simple<T> { type S = T; }
    pub struct Resv<'v, T: Av<'v>>(PhantomData<&'v T>); pub struct Frz; impl Frz { fn reserve<T: Av<'static>>(&self) -> Resv<'static, T> { loop {} } }
    pub struct Typed<'v, T: Sv<'v>>(PhantomData<&'v T>); impl<'v, T: Sv<'v>> Typed<'v, T> { fn new(x: u32) -> Option<Self> { None } }
    pub struct Def; impl<'v> Sv<'v> for Def {}
    impl<'v, T> Av<'v> for Cx<T> where T: Cv<'v>, T::Frozen: Asb<'static> { type S = T; }
    pub fn a<'v, T>(x: T, f: &Frz) where T: Cv<'v>, T::Frozen: Asb<'static> { let r = f.reserve::<Simple<T::Frozen>>(); }
    pub fn b<'v, T>(x: T, f: &Frz) where T: Cv<'v>, T::Frozen: Asb<'static> { if TypeId::of::<T::Frozen>() == TypeId::of::<Def>() { let t: Typed<'_, Def> = Typed::new(1).unwrap(); } }
    pub fn c<'v, T>(x: T, f: &Frz) where T: Cv<'v>, T::Frozen: Sv<'static> { need::<T::Frozen>(); } fn need<T: 'static>() {}
}
mod input {
    pub trait Input<'s>: 's { type Cursor: Clone; type Cache; fn begin(self) -> (Self::Cursor, Self::Cache); }
    pub trait Ex<'s, I: Input<'s>>: 's { type Error; type State; type Context: 's; }
    pub struct Er<C, E> { alt: Option<(C, E)>, sec: Vec<(C, E)> } impl<C, E> Default for Er<C, E> { fn default() -> Self { loop {} } }
    pub struct Ref<'s, 'p, I: Input<'s>, E: Ex<'s, I>> { cursor: I::Cursor, cache: &'p mut I::Cache, errors: &'p mut Er<I::Cursor, E::Error>, state: &'p mut E::State, ctx: &'p E::Context }
    impl<'s, 'p, I: Input<'s>, E: Ex<'s, I>> Ref<'s, 'p, I, E> {
        fn with<'q, J, F, O>(&'q mut self, start: J::Cursor, cache: &'q mut J::Cache, new: &'q mut Er<J::Cursor, F::Error>, f: impl FnOnce(&mut Ref<'s, 'q, J, F>) -> O) -> O
        where 'p: 'q, J: Input<'s>, F: Ex<'s, J, State = E::State, Context = E::Context, Error = E::Error> { loop {} }
    }
    pub trait Mode { type Out<T>; } pub struct Emit; impl Mode for Emit { type Out<T> = T; }
    pub trait Pa<'s, I: Input<'s>, O, E: Ex<'s, I>> { fn go<M: Mode>(&self, i: &mut Ref<'s, '_, I, E>) -> Result<M::Out<O>, ()>; fn then<U, B: Pa<'s, I, U, E>>(self, b: B) -> Then<Self, B, U, E> where Self: Sized { loop {} } }
    pub struct Then<A, B, U, E>(A, B, std::marker::PhantomData<(U, E)>);
    impl<'s, I: Input<'s>, O, U, E: Ex<'s, I>, A: Pa<'s, I, O, E>, B: Pa<'s, I, U, E>> Pa<'s, I, O, E> for Then<A, B, U, E> { fn go<M: Mode>(&self, i: &mut Ref<'s, '_, I, E>) -> Result<M::Out<O>, ()> { loop {} } }
    impl<'s, I: Input<'s>, O, E: Ex<'s, I>, A: Pa<'s, I, O, E>> Pa<'s, I, O, E> for &A { fn go<M: Mode>(&self, i: &mut Ref<'s, '_, I, E>) -> Result<M::Out<O>, ()> { loop {} } }
    pub struct End<I, E>(std::marker::PhantomData<(I, E)>); fn end<'s, I: Input<'s>, E: Ex<'s, I>>() -> End<I, E> { loop {} } impl<'s, I: Input<'s>, E: Ex<'s, I>> Pa<'s, I, (), E> for End<I, E> { fn go<M: Mode>(&self, i: &mut Ref<'s, '_, I, E>) -> Result<M::Out<()>, ()> { loop {} } }
    pub struct Nest<A, B, J, F>(A, B, std::marker::PhantomData<(J, F)>);
    impl<A, B, J, F> Nest<A, B, J, F> {
      pub fn go1<'s, I, E, O, M: Mode>(&self, inp: &mut Ref<'s, '_, I, E>) -> Result<M::Out<O>, ()> where I: Input<'s>, E: Ex<'s, I>, B: Pa<'s, I, J, E>, J: Input<'s>, F: Ex<'s, J, State = E::State, Context = E::Context, Error = E::Error>, A: Pa<'s, J, O, F> {
        let inp2 = self.1.go::<Emit>(inp)?;
        let (start, mut cache) = inp2.begin();
        let res = inp.with(start, &mut cache, &mut Default::default(), |inp| (&self.0).then(end()).go::<M>(inp));
        let n = inp.errors.alt.take(); res
      }
      pub fn go2<'s, I, E, O, M: Mode>(&self, inp: &mut Ref<'s, '_, I, E>) -> Result<M::Out<O>, ()> where I: Input<'s>, E: Ex<'s, I>, B: Pa<'s, I, J, E>, J: Input<'s>, F: Ex<'s, J, State = E::State, Context = E::Context, Error = E::Error>, A: Pa<'s, J, O, F> {
        let (start, mut cache) = self.1.go::<Emit>(inp)?.begin();
        let res = inp.with(start, &mut cache, &mut Default::default(), |inp| self.0.go::<M>(inp)); res
      }
      pub fn go3<'s, I, E, O, M: Mode>(&self, inp: &mut Ref<'s, '_, I, E>, j: J) where I: Input<'s>, E: Ex<'s, I>, J: Input<'s>, F: Ex<'s, J, State = E::State, Context = E::Context, Error = E::Error> {
        let (start, mut cache) = j.begin();
        inp.with(start, &mut cache, &mut Default::default(), |i: &mut Ref<'s, '_, J, F>| {});
      }
    }
}
mod inp4 {
    pub trait Input<'s>: 's { type Cache; }
    pub struct Ref<'s, 'p, I: Input<'s>> { cache: &'p mut I::Cache }
    fn with<'q, 's, J: Input<'s>>(cache: &'q mut J::Cache, f: impl FnOnce(&mut Ref<'s, 'q, J>)) { loop {} }
    pub fn a<'s, J: Input<'s>>(mut cache: J::Cache) { with::<J>(&mut cache, |i| {}); }
}
fn main() {}
