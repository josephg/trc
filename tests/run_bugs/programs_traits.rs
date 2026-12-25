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

mod paths_in_constants {
    trait Table {}
    trait Source {
        type Target;
        fn fields<F: Mapper<Self>>(&self, f: F) -> F::Out
        where
            Self: Sized,
        {
            f.map(self)
        }
    }
    trait Mapper<S> {
        type Out;
        fn map(self, s: &S) -> Self::Out;
    }
    trait JoinTo<T> {
        type From;
        type On;
        fn target(rhs: T) -> (Self::From, Self::On);
    }
    #[derive(Default)]
    struct Alias<S> {
        s: S,
    }
    impl<S: Source> Alias<S> {
        fn fields<F>(&self, f: F) -> F::Out
        where
            F: Mapper<S>,
        {
            self.s.fields(f)
        }
    }
    impl<T, S> JoinTo<T> for Alias<S>
    where
        T: Table,
        S: Source + Default,
        S::Target: JoinTo<T>,
        <S::Target as JoinTo<T>>::On: Mapper<S>,
    {
        type From = <S::Target as JoinTo<T>>::From;
        type On = <<S::Target as JoinTo<T>>::On as Mapper<S>>::Out;
        fn target(rhs: T) -> (Self::From, Self::On) {
            let (a, b) = <S::Target as JoinTo<T>>::target(rhs);
            (a, Self::default().fields(b))
        }
    }
    #[derive(Default)]
    struct Src;
    struct Users;
    struct Posts;
    impl Table for Posts {}
    impl Source for Src {
        type Target = Users;
    }
    impl JoinTo<Posts> for Users {
        type From = u8;
        type On = u16;
        fn target(_: Posts) -> (u8, u16) {
            (1, 2)
        }
    }
    impl<S> Mapper<S> for u16 {
        type Out = String;
        fn map(self, _: &S) -> String {
            format!("m{self}")
        }
    }
    pub fn main() {
        println!("{:?}", <Alias<Src> as JoinTo<Posts>>::target(Posts));
    }
}

mod bound_without_lifetime {
    struct Info(u64);
    trait With<'a>: 'a {
        type Output;
        fn with(self, i: &Info) -> Self::Output;
    }
    impl<'a, F, R> With<'a> for F
    where
        F: FnOnce(&Info) -> R,
        F: 'a,
    {
        type Output = R;
        fn with(self, i: &Info) -> R {
            self(i)
        }
    }
    struct Stat {
        rss: u64,
    }
    impl Stat {
        fn bytes(&self) -> impl crate::bound_without_lifetime::With<Output = u64> {
            move |i: &Info| self.rss * i.0
        }
        fn two(&self, n: u64) -> impl With<'_, Output = (u64, u64)> {
            move |i: &Info| (self.rss * i.0, n)
        }
    }
    pub fn main() {
        let s = Stat { rss: 3 };
        println!("{} {:?}", s.bytes().with(&Info(7)), s.two(1).with(&Info(2)));
    }
}

mod future_is_send {
    // Is the future of a generic async fn `Send`, where that follows from bounds of the caller?
    use std::future::Future;
    use std::pin::Pin;
    use std::task::{Context, Poll};
    trait Buf {}
    impl Buf for u8 {}
    struct Connection<T, D: Buf>(T, D);
    impl<T: Unpin, D: Buf + Unpin> Future for Connection<T, D> {
        type Output = ();
        fn poll(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> {
            Poll::Ready(())
        }
    }
    impl<T, D: Buf> Unpin for Connection<T, D> {}
    enum Either<A, B> {
        Left(A),
        Right(B),
    }
    struct Select<A, B>(Option<(A, B)>);
    impl<A: Unpin, B: Unpin> Unpin for Select<A, B> {}
    impl<A: Future + Unpin, B: Future + Unpin> Future for Select<A, B> {
        type Output = Either<(A::Output, B), (B::Output, A)>;
        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
            let (mut a, b) = self.0.take().unwrap();
            match Pin::new(&mut a).poll(cx) {
                Poll::Ready(x) => Poll::Ready(Either::Left((x, b))),
                Poll::Pending => Poll::Pending,
            }
        }
    }
    fn select<A: Future + Unpin, B: Future + Unpin>(a: A, b: B) -> Select<A, B> {
        Select(Some((a, b)))
    }
    fn execute<F: Future<Output = ()> + Send + 'static>(f: F) {
        let mut f = Box::pin(f);
        println!("{}", f.as_mut().poll(&mut Context::from_waker(std::task::Waker::noop())).is_ready());
    }
    async fn task<C, D>(conn: C, drop_rx: D, cancel: String)
    where
        C: Future + Unpin,
        D: Future<Output = ()> + Unpin,
    {
        match select(conn, drop_rx).await {
            Either::Left(_) => {}
            Either::Right(((), conn)) => {
                drop(cancel);
                let _ = conn.await;
            }
        }
    }
    fn one<T, D>(conn: Connection<T, D>)
    where
        T: Send + Unpin + 'static,
        D: Buf + Unpin + Send + 'static,
    {
        execute(task(conn, std::future::ready(()), String::new()));
    }
    pub fn main() {
        one(Connection(1u8, 2u8));
    }
}

mod output_held_is_send {
    // The future of an async fn holds an associated type across an await: `Map<..>::Output`, which the bounds of its impl tell.
    use std::future::Future;
    use std::pin::Pin;
    use std::task::{Context, Poll};
    struct Connection<T>(T);
    impl<T> Future for Connection<T> {
        type Output = Result<(), u8>;
        fn poll(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Self::Output> {
            Poll::Ready(Err(1))
        }
    }
    impl<T> Unpin for Connection<T> {}
    trait FnOnce1<A> {
        type Output;
        fn call_once(self, arg: A) -> Self::Output;
    }
    impl<T, A, R> FnOnce1<A> for T
    where
        T: FnOnce(A) -> R,
    {
        type Output = R;
        fn call_once(self, arg: A) -> R {
            self(arg)
        }
    }
    struct MapErrFn<F>(F);
    impl<F, T, E> FnOnce1<Result<T, E>> for MapErrFn<F>
    where
        F: FnOnce1<E>,
    {
        type Output = Result<T, F::Output>;
        fn call_once(self, arg: Result<T, E>) -> Self::Output {
            match arg {
                Ok(x) => Ok(x),
                Err(e) => Err(self.0.call_once(e)),
            }
        }
    }
    struct Map<Fut, F>(Option<(Fut, F)>);
    impl<Fut: Unpin, F> Unpin for Map<Fut, F> {}
    impl<Fut: Unpin, F, T> Future for Map<Fut, F>
    where
        Fut: Future,
        F: FnOnce1<Fut::Output, Output = T>,
    {
        type Output = T;
        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<T> {
            let (mut a, f) = self.0.take().unwrap();
            match Pin::new(&mut a).poll(cx) {
                Poll::Ready(x) => Poll::Ready(f.call_once(x)),
                Poll::Pending => Poll::Pending,
            }
        }
    }
    enum Either<A, B> {
        Left(A),
        Right(B),
    }
    async fn select<A: Future + Unpin, B: Future + Unpin>(a: A, b: B, left: bool) -> Either<(A::Output, B), (B::Output, A)> {
        if left {
            Either::Left((a.await, b))
        } else {
            Either::Right((b.await, a))
        }
    }
    fn execute<F: Future<Output = ()> + Send + 'static>(f: F) {
        let mut f = Box::pin(f);
        println!("{}", f.as_mut().poll(&mut Context::from_waker(std::task::Waker::noop())).is_ready());
    }
    async fn task<C, D>(conn: C, drop_rx: D, left: bool, cancel: String)
    where
        C: Future + Unpin,
        D: Future<Output = ()> + Unpin,
    {
        match select(conn, drop_rx, left).await {
            Either::Left(_) => {}
            Either::Right(((), conn)) => {
                drop(cancel);
                let _ = conn.await;
            }
        }
    }
    fn one<T>(conn: Connection<T>, left: bool)
    where
        T: Send + Unpin + 'static,
    {
        let conn = Map(Some((conn, MapErrFn(|e| println!("error {e}")))));
        execute(task(conn, std::future::ready(()), left, String::new()));
    }
    pub fn main() {
        one(Connection(1u8), true);
        one(Connection(1u8), false);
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
    print!("paths_in_constants: ");
    paths_in_constants::main();
    print!("bound_without_lifetime: ");
    bound_without_lifetime::main();
    print!("future_is_send: ");
    future_is_send::main();
    print!("output_held_is_send: ");
    output_held_is_send::main();
}
