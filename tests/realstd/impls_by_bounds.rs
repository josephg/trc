// Which impl is meant, or what a type is, that only all bounds of an impl together tell, or what comes later in the body.
#![allow(dead_code)]
mod intod {
    struct C<'a, T>(&'a T);
    trait Ty {}
    impl Ty for u8 {}
    trait I<T, P, R>: 'static {
        fn into(self) -> u8;
    }
    impl<T, F, A: Ty, B: Ty, R: Ty> I<T, (A, B), R> for F
    where
        F: Fn(A, B) -> R + 'static,
    {
        fn into(self) -> u8 {
            9
        }
    }
    impl<T, F, A: Ty, R: Ty> I<T, (C<'_, T>, A), R> for F
    where
        F: Fn(C<T>, A) -> R + 'static,
    {
        fn into(self) -> u8 {
            7
        }
    }
    fn w<T, F, A: Ty, R: Ty>(f: F) -> u8
    where
        F: Fn(A) -> R + 'static,
    {
        I::into(move |_: C<'_, T>, a: A| f(a))
    }
    pub fn main() {
        println!("{}", w::<u32, _, _, _>(|a: u8| a));
    }
}
mod inline {
    struct C<T>(T);
    trait Ty {}
    impl Ty for u8 {}
    impl Ty for i8 {}
    trait I<P> {
        fn into(self) -> u8;
    }
    impl<F, A: Ty> I<(A,)> for F
    where
        F: Fn(A),
    {
        fn into(self) -> u8 {
            9
        }
    }
    impl<T, F> I<(C<T>,)> for F
    where
        F: Fn(C<T>),
    {
        fn into(self) -> u8 {
            7
        }
    }
    pub fn main() {
        println!("{}", I::into(|_: C<u8>| {}));
    }
}
mod fnptr {
    struct C<T>(T);
    trait Ty {}
    impl Ty for u8 {}
    impl Ty for i8 {}
    trait I<P> {
        fn into(self) -> u8;
    }
    impl<F, A: Ty> I<(A,)> for F
    where
        F: Fn(A),
    {
        fn into(self) -> u8 {
            9
        }
    }
    impl<T, F> I<(C<T>,)> for F
    where
        F: Fn(C<T>),
    {
        fn into(self) -> u8 {
            7
        }
    }
    fn q(_: C<u8>) {}
    pub fn main() {
        println!("{}", I::into(q));
    }
}
mod ret {
    struct C<T>(T);
    trait Ty {}
    impl Ty for u8 {}
    impl Ty for i8 {}
    trait I<P> {
        fn into(self) -> u8;
    }
    impl<F, A, R: Ty> I<(A, R)> for F
    where
        F: Fn(A) -> R,
    {
        fn into(self) -> u8 {
            9
        }
    }
    impl<F, A> I<(A,)> for F
    where
        F: Fn(A) -> C<u8>,
    {
        fn into(self) -> u8 {
            7
        }
    }
    pub fn main() {
        println!("{}", I::into(|_: u8| C(1u8)));
    }
}
mod own {
    struct C;
    struct D;
    trait Ty {}
    impl Ty for u8 {}
    trait G {
        type O;
    }
    impl G for C {
        type O = D;
    }
    trait I<P> {
        fn into(self) -> u8;
    }
    impl<F: G<O = A>, A: Ty> I<(A,)> for F {
        fn into(self) -> u8 {
            9
        }
    }
    impl<F: G<O = D>> I<(D,)> for F {
        fn into(self) -> u8 {
            7
        }
    }
    pub fn main() {
        println!("{}", I::into(C));
    }
}
mod indexable {
    trait Ix {
        type Borrowed<'a>: 'a
        where
            Self: 'a;
        type Type: ?Sized;
        fn get(&self, i: usize) -> Self::Borrowed<'_>;
    }
    trait AsIx<M: Ix> {
        fn as_ix(&self) -> &M::Type;
    }
    struct Mb<O>(Vec<O>);
    impl<O: Copy> Ix for Mb<O> {
        type Borrowed<'a>
            = &'a [O]
        where
            O: 'a;
        type Type = [u8];
        fn get(&self, _i: usize) -> &[O] {
            &self.0
        }
    }
    struct Fa<T>(T);
    impl<T: AsRef<[u8]>, O: Copy> AsIx<Mb<O>> for Fa<T> {
        fn as_ix(&self) -> &[u8] {
            self.0.as_ref()
        }
    }
    pub fn main() {
        println!("{:?}", AsIx::<Mb<u8>>::as_ix(&Fa(vec![1u8])));
    }
}
mod callee {
    trait Mi {
        type Abi: Ab<I = Self>;
    }
    trait Ab {
        type I: Mi<Abi = Self>;
    }
    struct Ca<T>(std::marker::PhantomData<T>);
    struct Ik<P>(P);
    struct Pd<P>(P);
    trait Pt: 'static {}
    impl Pt for u8 {}
    impl<P: Pt> Mi for Ik<P> {
        type Abi = Pd<P>;
    }
    impl<P: Pt> Ab for Pd<P> {
        type I = Ik<P>;
    }
    trait Es<I: Mi> {
        fn new(a: &Ca<I::Abi>) -> Self;
    }
    struct E<P>(std::marker::PhantomData<P>);
    impl<P> Es<Ik<P>> for E<P>
    where
        P: Pt,
    {
        fn new(_a: &Ca<Pd<P>>) -> Self {
            E(std::marker::PhantomData)
        }
    }
    pub fn main() {
        let _: E<u8> = Es::<Ik<u8>>::new(&Ca(std::marker::PhantomData));
        println!("ok");
    }
}
mod u128 {
    #[derive(Default)]
    struct Sw {
        c: std::collections::HashMap<u128, u8>,
    }
    impl Sw {
        fn v(self) -> Vec<(u128, u8)> {
            let mut v: Vec<_> = self.c.into_iter().collect();
            v.sort_unstable_by_key(|&(i, _)| i);
            let mut r: Vec<Vec<(u128, u8)>> = vec![];
            let mut l = None;
            for (i, b) in v {
                match l {
                    Some(x) if x + 1 == i => {}
                    _ => r.push(vec![]),
                }
                l = Some(i);
                r.last_mut().unwrap().push((i, b));
            }
            r.concat()
        }
    }
    pub fn main() {
        let mut s = Sw::default();
        s.c.insert(1 << 100, 1);
        s.c.insert(1, 3);
        s.c.insert(2, 4);
        println!("{:?}", s.v());
    }
}
mod fromstr {
    use std::error::Error;
    use std::str::FromStr;
    #[derive(Debug)]
    enum De {
        Ex(Box<dyn Error + Send + Sync>),
    }
    fn tr<T>(s: &str) -> Result<T, De>
    where
        T: FromStr,
        <T as FromStr>::Err: Sync + Send + Error + 'static,
    {
        let x = s.parse().map_err(|e| {
            let b = Box::new(e);
            De::Ex(b)
        })?;
        Ok(x)
    }
    pub fn main() {
        println!("{:?} {}", tr::<u8>("5").unwrap(), tr::<u8>("x").is_err());
    }
}
mod lookup {
    use std::ops::{Deref, DerefMut};
    fn f(l: &Box<dyn Deref<Target = [u8]> + Send>) -> &[u8] {
        l.deref()
    }
    fn g<'a>(l: &'a (dyn Deref<Target = str> + 'a)) -> &'a str {
        l
    }
    fn h(l: &dyn Deref<Target = str>) -> usize {
        l.len() + (**l).len()
    }
    fn m(l: &mut dyn DerefMut<Target = Vec<u8>>) {
        l.push(1);
        let v: &mut Vec<u8> = l;
        v.push(2);
    }
    pub fn main() {
        let b: Box<dyn Deref<Target = [u8]> + Send> = Box::new(vec![1u8, 2]);
        let mut v = Box::new(vec![7]);
        m(&mut v);
        println!("{:?} {} {} {v:?}", f(&b), g(&String::from("s")), h(&String::from("abc")));
    }
}
mod s_inf {
    struct Inf<F>(F);
    impl<F: Tf> Fu for Inf<F> {
        type Output = Result<F::Ok, F::Error>;
    }
    trait Tf {
        type Out;
        type Ok;
        type Error;
    }
    struct R<T, E>(T, E);
    trait Fu {
        type Output;
    }
    impl<F: ?Sized, T, E> Tf for F
    where
        F: Fu<Output = Result<T, E>>,
    {
        type Out = u8;
        type Ok = T;
        type Error = E;
    }
    trait F1<A> {
        type Output;
    }
    impl<T, A, R> F1<A> for T
    where
        T: FnOnce(A) -> R,
    {
        type Output = R;
    }
    struct Men<F>(F);
    impl<F, T, E> F1<Result<T, E>> for Men<F>
    where
        F: F1<E>,
    {
        type Output = Result<T, F::Output>;
    }
    struct Mp<A, F>(A, F);
    impl<A, F, T> Fu for Mp<A, F>
    where
        A: Fu,
        F: F1<A::Output, Output = T>,
    {
        type Output = T;
    }
    trait Ex: Tf + Sized {
        fn and<B, F: FnOnce(Self::Ok) -> B>(self, f: F) -> B {
            loop {
                let _ = &f;
                if true {
                    panic!()
                }
            }
        }
    }
    impl<T: Tf> Ex for T {}
    trait Cs {
        type C: Clone;
        type E;
        type F: Fu<Output = Result<Self::C, Self::E>>;
    }
    fn go<C: Cs>(c: C::F) {
        let _ = move || Mp(Inf(c), Men(|_: C::E| 7u32)).and(|x| x.clone());
    }
    struct A;
    impl Cs for A {
        type C = u8;
        type E = u16;
        type F = A;
    }
    impl Fu for A {
        type Output = Result<u8, u16>;
    }
    pub fn main() {
        go::<A>(A);
        println!("1");
    }
}
mod me1 {
    use std::error::Error as E0;
    use std::future::Future;
    use std::pin::Pin;
    use std::task::{Context, Poll};
    trait Tf: Future {
        type Ok;
        type Error;
    }
    impl<F: ?Sized, T, E> Tf for F
    where
        F: Future<Output = Result<T, E>>,
    {
        type Ok = T;
        type Error = E;
    }
    struct Inf<F>(F);
    impl<F: Tf> Future for Inf<F> {
        type Output = Result<F::Ok, F::Error>;
        fn poll(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Self::Output> {
            loop {}
        }
    }
    trait F1<A> {
        type Output;
        fn c1(self, a: A) -> Self::Output;
    }
    impl<T, A, R> F1<A> for T
    where
        T: FnOnce(A) -> R,
    {
        type Output = R;
        fn c1(self, a: A) -> R {
            self(a)
        }
    }
    struct Men<F>(F);
    impl<F, T, E> F1<Result<T, E>> for Men<F>
    where
        F: F1<E>,
    {
        type Output = Result<T, F::Output>;
        fn c1(self, a: Result<T, E>) -> Self::Output {
            a.map_err(|e| self.0.c1(e))
        }
    }
    struct Mp<A, F>(A, F);
    impl<A, F, T> Future for Mp<A, F>
    where
        A: Future,
        F: F1<A::Output, Output = T>,
    {
        type Output = T;
        fn poll(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<T> {
            loop {}
        }
    }
    struct Me<A, F>(Mp<Inf<A>, Men<F>>);
    impl<A, F> Future for Me<A, F>
    where
        Mp<Inf<A>, Men<F>>: Future,
    {
        type Output = <Mp<Inf<A>, Men<F>> as Future>::Output;
        fn poll(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Self::Output> {
            loop {}
        }
    }
    struct Ad<A, B, F>(A, Option<B>, F);
    trait Te: Tf {
        fn me<E, F: FnOnce(Self::Error) -> E>(self, f: F) -> Me<Self, F>
        where
            Self: Sized,
        {
            Me(Mp(Inf(self), Men(f)))
        }
        fn and<B, F>(self, f: F) -> Ad<Self, B, F>
        where
            F: FnOnce(Self::Ok) -> B,
            B: Tf<Error = Self::Error>,
            Self: Sized,
        {
            Ad(self, None, f)
        }
    }
    impl<F: ?Sized + Tf> Te for F {}
    trait Cn {
        fn connected(&self) -> u8;
    }
    trait Cs {
        type C: Cn + Unpin + Send + 'static;
        type Error: Into<Box<dyn E0 + Send + Sync>>;
        type Future: Future<Output = Result<Self::C, Self::Error>> + Unpin + Send + 'static;
    }
    trait Co: Sized {
        type Sv: Cs;
        fn connect(self, u: u8) -> <Self::Sv as Cs>::Future;
    }
    struct Er;
    impl Er {
        fn new<T: Into<Box<dyn E0 + Send + Sync>>>(t: T) -> Er {
            let _ = t.into();
            Er
        }
    }
    struct Rd<T>(T);
    impl<T: Unpin> Future for Rd<T> {
        type Output = T;
        fn poll(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<T> {
            loop {}
        }
    }
    fn hy<C: Co + Clone + Send + Sync + 'static>(c: C) -> u8 {
        let k = c.connect(1).me(|s| Er::new(s)).and(move |io| {
            let n = io.connected();
            Rd(Ok::<u8, Er>(n))
        });
        let _ = k;
        3
    }
    #[derive(Clone)]
    struct Q;
    impl Cn for Q {
        fn connected(&self) -> u8 {
            1
        }
    }
    impl Co for Q {
        type Sv = Q;
        fn connect(self, _: u8) -> Rd<Result<Q, std::fmt::Error>> {
            Rd(Ok(Q))
        }
    }
    impl Cs for Q {
        type C = Q;
        type Error = std::fmt::Error;
        type Future = Rd<Result<Q, std::fmt::Error>>;
    }
    pub fn main() {
        println!("{}", 3);
        let _ = hy::<Q>;
    }
}
// What an impl says of an associated type counts also where there are parameters in it: `Ptr` is `Copy` in `copied`.
mod inv {
    use std::marker::PhantomData;
    pub trait Al {}
    impl Al for u8 {}
    pub enum Shared {}
    pub trait Inv { type A; }
    impl<A, L: Al> Inv for (A, L) { type A = A; }
    struct Ptr<I: Inv>(u8, PhantomData<I>);
    impl<I: Inv<A = Shared>> Copy for Ptr<I> {}
    impl<I: Inv<A = Shared>> Clone for Ptr<I> { fn clone(&self) -> Self { *self } }
    fn copied<L: Al>(c: Ptr<(Shared, L)>) -> u8 { let a = c; let b = c; a.0 + b.0 }
    pub fn main() { println!("{}", copied::<u8>(Ptr(4, PhantomData))); }
}
// Which fields name a type of a parameter is told by their place, and a comma may end a variant.
mod fields {
    pub trait Tr { type Of; }
    impl Tr for i32 { type Of = u8; }
    #[derive(PartialEq, Debug)]
    enum E<B: Tr> { Tuple(u8, u8,), Named { b: B::Of }, }
    pub fn main() { println!("{:?} {}", E::<i32>::Tuple(1, 2), E::<i32>::Named { b: 3 } == E::Named { b: 3 }); }
}
fn main() {
    inv::main();
    fields::main();
    intod::main();
    inline::main();
    fnptr::main();
    ret::main();
    own::main();
    indexable::main();
    callee::main();
    u128::main();
    fromstr::main();
    lookup::main();
    s_inf::main();
    me1::main();
}
