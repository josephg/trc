// What the traits of real programs asked: each module is one case.
#![allow(warnings)]
#![recursion_limit = "256"]
mod future_with_bounds {
    use std::future::{ready, Future, Ready};
    use std::pin::Pin;
    pub trait Consumer<Item, Fut: Future<Output = Item>> {
        type Output;
        fn send(self: Pin<&mut Self>, f: Fut) -> impl Future<Output = u8>;
        fn flush(self: Pin<&mut Self>) -> impl Future<Output = Self::Output>;
    }
    pub trait CS {
        type Item;
        type Future: Future<Output = Self::Item>;
        async fn drive<C>(self, c: C) -> C::Output
        where
            C: Consumer<Self::Item, Self::Future>;
        fn lim(&self) -> u8;
    }
    struct FromS<T>(Vec<T>);
    impl<T> CS for FromS<T> {
        type Item = T;
        type Future = Ready<T>;
        async fn drive<C>(self, mut c: C) -> C::Output
        where
            C: Consumer<Self::Item, Self::Future>,
        {
            let mut c = std::pin::pin!(c);
            for x in self.0 {
                c.as_mut().send(ready(x)).await;
            }
            c.as_mut().flush().await
        }
        fn lim(&self) -> u8 {
            1
        }
    }
    struct Into2<T>(FromS<T>);
    impl<T> CS for Into2<T> {
        type Item = T;
        type Future = Ready<T>;
        async fn drive<C>(self, c: C) -> C::Output
        where
            C: Consumer<Self::Item, Self::Future>,
        {
            self.0.drive(c).await
        }
        fn lim(&self) -> u8 {
            self.0.lim()
        }
    }
    struct Cnt(u8);
    impl<T> Consumer<T, Ready<T>> for Cnt {
        type Output = u8;
        async fn send(mut self: Pin<&mut Self>, f: Ready<T>) -> u8 {
            f.await;
            self.0 += 1;
            0
        }
        async fn flush(self: Pin<&mut Self>) -> u8 {
            self.0
        }
    }
    pub fn main() {
        let mut f = std::pin::pin!(Into2(FromS(vec!['a', 'b'])).drive(Cnt(0)));
        if let std::task::Poll::Ready(n) = f.as_mut().poll(&mut std::task::Context::from_waker(std::task::Waker::noop())) {
            println!("{n}");
        }
    }
}

mod item_of_supertrait {
    pub trait Tr<X> {}
    impl<T> Tr<T> for R<T> {}
    pub trait Con<I, F: Tr<I>> {
        type Out;
        fn go(self) -> Self::Out;
    }
    pub trait CS: Sized {
        type Item;
        type Fut: Tr<Self::Item>;
        fn drive<C>(self, c: C) -> C::Out
        where
            C: Con<Self::Item, Self::Fut>;
    }
    struct A<T>(T);
    struct R<T>(T);
    impl<T> CS for A<T> {
        type Item = T;
        type Fut = R<T>;
        fn drive<C>(self, c: C) -> C::Out
        where
            C: Con<Self::Item, Self::Fut>,
        {
            c.go()
        }
    }
    struct B<T>(A<T>);
    impl<T> CS for B<T> {
        type Item = T;
        type Fut = R<T>;
        fn drive<C>(self, c: C) -> C::Out
        where
            C: Con<Self::Item, Self::Fut>,
        {
            self.0.drive(c)
        }
    }
    struct K;
    impl<T> Con<T, R<T>> for K {
        type Out = u8;
        fn go(self) -> u8 {
            7
        }
    }
    pub fn main() {
        println!("{}", B(A(1u8)).drive(K));
    }
}

mod target_named_by_bound {
    use std::ops::Deref;
    trait TW {
        type V: ?Sized;
    }
    trait Ser {
        type W: TW;
    }
    struct Via<T: Deref>(<<T as Deref>::Target as Ser>::W)
    where
        T::Target: Ser;
    impl<T, U: ?Sized> TW for Via<T>
    where
        T: Deref<Target = U>,
        U: Ser,
    {
        type V = T;
    }
    struct Bw;
    impl TW for Bw {
        type V = [u8];
    }
    impl Ser for [u8] {
        type W = Bw;
    }
    impl Ser for Vec<u8> {
        type W = Via<Vec<u8>>;
    }
    pub fn main() {
        println!("{}", std::any::type_name::<<<Vec<u8> as Ser>::W as TW>::V>());
    }
}

mod writers {
    use std::{
        io::{self, Write},
        marker::PhantomData,
        ops::Deref,
    };
    type R<T> = io::Result<T>;
    trait TW {
        type Value: ?Sized;
        fn one<W: Write>(&self, w: W, v: &Self::Value) -> R<()>
        where
            Self: Sized;
    }
    trait Ser {
        type TypeWriter: TW<Value = Self>;
        fn writer() -> R<Self::TypeWriter>;
    }
    struct Via<T: Deref>
    where
        <T as Deref>::Target: Ser,
    {
        inner: <<T as Deref>::Target as Ser>::TypeWriter,
    }
    impl<T, U: ?Sized> TW for Via<T>
    where
        T: Deref<Target = U>,
        U: Ser,
    {
        type Value = T;
        fn one<W: Write>(&self, w: W, v: &T) -> R<()> {
            self.inner.one(w, v)
        }
    }
    struct Bw;
    impl TW for Bw {
        type Value = [u8];
        fn one<W: Write>(&self, mut w: W, v: &[u8]) -> R<()> {
            w.write_all(v)
        }
    }
    impl Ser for [u8] {
        type TypeWriter = Bw;
        fn writer() -> R<Bw> {
            Ok(Bw)
        }
    }
    macro_rules! im { ([$($g:tt)*] $T:ty => $U:ty $(where $($b:tt)+)*) => { impl<$($g)*> Ser for $T $(where $($b)+)* { type TypeWriter = Via<$T>; fn writer() -> R<Via<$T>> { Ok(Via { inner: <$U>::writer()? }) } } } }
    im!([] Vec<u8> => [u8]);
    im!(['a] &'a [u8] => [u8]);
    pub fn main() {
        let mut o = vec![];
        Vec::<u8>::writer().unwrap().one(&mut o, &vec![1, 2]).unwrap();
        println!("{o:?}");
    }
}

mod bounds_for_all {
    trait R {
        type Error;
    }
    trait An<'a, A>: R {
        fn an(&mut self, a: &'a A) -> Result<(), Self::Error>;
    }
    struct W2;
    impl R for W2 {
        type Error = u8;
    }
    impl<'a, A> An<'a, A> for W2 {
        fn an(&mut self, _: &'a A) -> Result<(), u8> {
            Err(3)
        }
    }
    fn best<'a, W, A>(doc: &'a A, out: &mut W) -> Result<(), W::Error>
    where
        for<'b> W: An<'b, A>,
        W: ?Sized,
    {
        out.an(doc)
    }
    pub fn main() {
        println!("{:?}", best(&1, &mut W2));
    }
}

mod supertrait_names_type {
    trait Body {
        type Data;
    }
    trait Ex<F> {
        fn e(&self, f: F);
    }
    struct Up<B>(B);
    struct H2<F, B: Body, E>(F, B, E);
    trait U<B> {
        fn u(&self, b: Up<B>);
    }
    impl<E, B> U<B> for E
    where
        E: Ex<Up<B>>,
    {
        fn u(&self, b: Up<B>) {
            self.e(b)
        }
    }
    impl<F, B: Body, E> std::future::Future for H2<F, B, E> {
        type Output = ();
        fn poll(self: std::pin::Pin<&mut Self>, _: &mut std::task::Context<'_>) -> std::task::Poll<()> {
            panic!()
        }
    }
    trait Sealed<T> {}
    trait Ser<F, B: Body>: U<B::Data> + Sealed<(F, B)> + Clone {
        fn x(&mut self, f: H2<F, B, Self>);
    }
    impl<E, F, B> Ser<F, B> for E
    where
        E: Clone,
        E: Ex<H2<F, B, E>>,
        E: U<B::Data>,
        H2<F, B, E>: std::future::Future<Output = ()>,
        B: Body,
    {
        fn x(&mut self, f: H2<F, B, E>) {
            self.e(f)
        }
    }
    impl<E, F, B> Sealed<(F, B)> for E
    where
        E: Clone,
        E: Ex<H2<F, B, E>>,
        E: U<B::Data>,
        H2<F, B, E>: std::future::Future<Output = ()>,
        B: Body,
    {
    }
    trait HS<A, B: Body>: Ser<A, B> {}
    impl<A, B: Body, T: Ser<A, B>> HS<A, B> for T {}
    pub fn main() {}
}

mod supertrait_of_supertrait {
    trait Body {
        type D;
    }
    trait Up<X> {}
    trait Ser<B: Body>: Up<B::D> {}
    trait HS<B: Body>: Ser<B> {}
    impl<B: Body, T: Ser<B>> HS<B> for T {}
    pub fn main() {}
}

mod parameters_in_any_order {
    trait Body {
        type D;
    }
    trait Up<X> {}
    trait Ser<B: Body>: Up<B::D> {}
    trait HS<B: Body>: Ser<B> {}
    impl<T: Ser<B>, B: Body> HS<B> for T {}
    pub fn main() {}
}

mod trait_alone {
    trait Body {
        type D;
    }
    trait Up<X> {}
    trait Ser<B: Body>: Up<B::D> {}
    trait HS<B: Body>: Ser<B> {}
    pub fn main() {}
}

mod wake_for_parts {
    use std::{
        future::Future,
        marker::PhantomData,
        sync::Arc,
        task::{Wake, Waker},
    };
    struct Shared;
    struct Local;
    struct Join<S, T>(PhantomData<S>, Option<T>);
    impl<T: Send + 'static> Wake for Join<Shared, T> {
        fn wake(self: Arc<Self>) {}
    }
    unsafe impl<S: Send, T: Send> Sync for Join<S, T> {}
    fn task<S, F: Future>(_: F) -> Arc<Join<S, F::Output>> {
        Arc::new(Join(PhantomData, None))
    }
    fn spawn<F>(f: F) -> Waker
    where
        F: Future + Send + 'static,
        F::Output: Send + 'static,
    {
        let j = task::<Shared, _>(f);
        (move |_: u8| {
            let w = Waker::from(j.clone());
            w
        })(1)
    }
    pub fn main() {
        let w = spawn(async { 3u8 });
        println!("{}", w.will_wake(&w));
    }
}

mod many_parameters {
    trait B {
        fn n() -> usize;
    }
    trait F<S, D: B> {
        fn f(d: usize) -> usize;
    }
    trait C<T, D> {
        const C: usize;
    }
    impl<T, U, D> C<T, D> for std::marker::PhantomData<(U, T)> {
        const C: usize = 1;
    }
    impl<
            T0,
            T1,
            T2,
            T3,
            T4,
            T5,
            T6,
            T7,
            T8,
            T9,
            T10,
            T11,
            T12,
            T13,
            T14,
            T15,
            T16,
            T17,
            T18,
            T19,
            T20,
            T21,
            T22,
            T23,
            T24,
            T25,
            T26,
            T27,
            T28,
            T29,
            T30,
            T31,
            S0,
            S1,
            S2,
            S3,
            S4,
            S5,
            S6,
            S7,
            S8,
            S9,
            S10,
            S11,
            S12,
            S13,
            S14,
            S15,
            S16,
            S17,
            S18,
            S19,
            S20,
            S21,
            S22,
            S23,
            S24,
            S25,
            S26,
            S27,
            S28,
            S29,
            S30,
            S31,
            D: B,
        >
        F<
            (
                S0,
                S1,
                S2,
                S3,
                S4,
                S5,
                S6,
                S7,
                S8,
                S9,
                S10,
                S11,
                S12,
                S13,
                S14,
                S15,
                S16,
                S17,
                S18,
                S19,
                S20,
                S21,
                S22,
                S23,
                S24,
                S25,
                S26,
                S27,
                S28,
                S29,
                S30,
                S31,
            ),
            D,
        >
        for (
            T0,
            T1,
            T2,
            T3,
            T4,
            T5,
            T6,
            T7,
            T8,
            T9,
            T10,
            T11,
            T12,
            T13,
            T14,
            T15,
            T16,
            T17,
            T18,
            T19,
            T20,
            T21,
            T22,
            T23,
            T24,
            T25,
            T26,
            T27,
            T28,
            T29,
            T30,
            T31,
        )
    where
        S0: Into<T0>,
        S1: Into<T1>,
        S2: Into<T2>,
        S3: Into<T3>,
        S4: Into<T4>,
        S5: Into<T5>,
        S6: Into<T6>,
        S7: Into<T7>,
        S8: Into<T8>,
        S9: Into<T9>,
        S10: Into<T10>,
        S11: Into<T11>,
        S12: Into<T12>,
        S13: Into<T13>,
        S14: Into<T14>,
        S15: Into<T15>,
        S16: Into<T16>,
        S17: Into<T17>,
        S18: Into<T18>,
        S19: Into<T19>,
        S20: Into<T20>,
        S21: Into<T21>,
        S22: Into<T22>,
        S23: Into<T23>,
        S24: Into<T24>,
        S25: Into<T25>,
        S26: Into<T26>,
        S27: Into<T27>,
        S28: Into<T28>,
        S29: Into<T29>,
        S30: Into<T30>,
        S31: Into<T31>,
    {
        fn f(d: usize) -> usize {
            d + D::n() + std::mem::size_of::<T31>() * 10 + std::mem::size_of::<S31>()
        }
    }
    struct P;
    impl B for P {
        fn n() -> usize {
            1000
        }
    }
    pub fn main() {
        println!(
            "{}",
            <(
                u8,
                u8,
                u8,
                u8,
                u8,
                u8,
                u8,
                u8,
                u8,
                u8,
                u8,
                u8,
                u8,
                u8,
                u8,
                u8,
                u8,
                u8,
                u8,
                u8,
                u8,
                u8,
                u8,
                u8,
                u8,
                u8,
                u8,
                u8,
                u8,
                u8,
                u8,
                u64
            ) as F<
                (
                    u8,
                    u8,
                    u8,
                    u8,
                    u8,
                    u8,
                    u8,
                    u8,
                    u8,
                    u8,
                    u8,
                    u8,
                    u8,
                    u8,
                    u8,
                    u8,
                    u8,
                    u8,
                    u8,
                    u8,
                    u8,
                    u8,
                    u8,
                    u8,
                    u8,
                    u8,
                    u8,
                    u8,
                    u8,
                    u8,
                    u8,
                    u32
                ),
                P,
            >>::f(5)
        );
    }
}

mod object_of_private_trait {
    pub trait Seed<'de> {
        type Value;
        fn go(self, x: &'de str) -> Self::Value;
    }
    mod e {
        pub(crate) struct EV(pub(crate) u8);
        pub(crate) trait ES {
            fn n(&mut self) -> u8;
        }
        impl<'de> super::Seed<'de> for &mut dyn ES {
            type Value = EV;
            fn go(self, x: &'de str) -> EV {
                EV(self.n() + x.len() as u8)
            }
        }
        pub(crate) struct Q;
        impl ES for Q {
            fn n(&mut self) -> u8 {
                3
            }
        }
    }
    pub fn main() {
        use e::ES;
        let mut q = e::Q;
        let d: &mut dyn ES = &mut q;
        println!("{}", d.go("ab").0);
    }
}

mod objects_of_private_traits {
    pub trait Seed {
        type Value;
    }
    mod e {
        struct EV;
        trait ES {}
        impl super::Seed for Box<dyn ES> {
            type Value = EV;
        }
        impl super::Seed for dyn ES {
            type Value = EV;
        }
        impl super::Seed for [&(dyn ES + Send); 2] {
            type Value = EV;
        }
    }
    pub fn main() {}
}

mod long_tuples {
    pub struct Yes;
    pub struct No;
    pub trait Any<T> {
        type Out: Any<Yes> + Any<No>;
    }
    impl Any<Yes> for Yes {
        type Out = Yes;
    }
    impl Any<No> for Yes {
        type Out = Yes;
    }
    impl Any<No> for No {
        type Out = No;
    }
    impl Any<Yes> for No {
        type Out = Yes;
    }
    pub trait Con {
        type Out: Any<Yes> + Any<No>;
    }
    struct A;
    struct B;
    impl Con for A {
        type Out = Yes;
    }
    impl Con for B {
        type Out = No;
    }
    macro_rules! imp {
    (@build start = [$($S:ident,)*], ts = [$T1:ident,], bounds = [$($b:tt)*], out = [$($o:tt)*],) => { impl<$($S,)*> Con for ($($S,)*) where $($S: Con,)* $($b)* $T1::Out: Any<$($o)*>, { type Out = <$T1::Out as Any<$($o)*>>::Out; } };
    (@build start = [$($S:ident,)*], ts = [$T1:ident, $($T:ident,)+], bounds = [$($b:tt)*], out = [$($o:tt)*],) => { imp! { @build start = [$($S,)*], ts = [$($T,)*], bounds = [$($b)* $T1::Out: Any<$($o)*>,], out = [<$T1::Out as Any<$($o)*>>::Out], } };
    ($T1:ident, $($T:ident,)+) => { imp! { @build start = [$T1, $($T,)*], ts = [$($T,)*], bounds = [], out = [$T1::Out], } };
}
    imp!(T1, T2,);
    imp!(T1, T2, T3,);
    imp!(T1, T2, T3, T4,);
    imp!(T1, T2, T3, T4, T5, T6, T7, T8, T9, T10,);
    fn n<T: Con>() -> &'static str
    where
        T::Out: 'static,
    {
        std::any::type_name::<T::Out>().rsplit(':').next().unwrap()
    }
    pub fn main() {
        println!("{} {} {}", n::<(A, B)>(), n::<(B, B, B)>(), n::<(B, B, A)>());
    }
}

fn main() {
    print!("future_with_bounds: ");
    future_with_bounds::main();
    print!("item_of_supertrait: ");
    item_of_supertrait::main();
    print!("target_named_by_bound: ");
    target_named_by_bound::main();
    print!("writers: ");
    writers::main();
    print!("bounds_for_all: ");
    bounds_for_all::main();
    print!("supertrait_names_type: ");
    supertrait_names_type::main();
    print!("supertrait_of_supertrait: ");
    supertrait_of_supertrait::main();
    print!("parameters_in_any_order: ");
    parameters_in_any_order::main();
    print!("trait_alone: ");
    trait_alone::main();
    print!("wake_for_parts: ");
    wake_for_parts::main();
    print!("many_parameters: ");
    many_parameters::main();
    print!("object_of_private_trait: ");
    object_of_private_trait::main();
    print!("objects_of_private_traits: ");
    objects_of_private_traits::main();
    print!("long_tuples: ");
    long_tuples::main();
}
