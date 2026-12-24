// Auto traits of types that name closures, futures and opaque types; fields with associated types in patterns and derived impls; `dyn Fn(A)` and `dyn Fn(&A)`.
#![allow(dead_code)]
mod send1 {
    use std::marker::PhantomData;
    trait Fu {
        type Output;
    }
    trait St {
        type Item;
    }
    struct Mp<F, G>(F, G);
    impl<F: Fu, G: FnOnce(F::Output) -> T, T> Fu for Mp<F, G> {
        type Output = T;
    }
    struct Is<F>(Option<F>);
    impl<F: Fu> St for Is<F> {
        type Item = F::Output;
    }
    struct Fi<S, U>(S, Option<U>);
    struct Fl<S: St>(Fi<S, S::Item>);
    impl<S: St> St for Fl<S>
    where
        S::Item: St,
    {
        type Item = <S::Item as St>::Item;
    }
    struct Pw<S>(S);
    impl<S: St> St for Pw<S> {
        type Item = S::Item;
    }
    struct Aq;
    impl Fu for Aq {
        type Output = Result<u8, u16>;
    }
    fn acq() -> impl Fu<Output = Result<u8, u16>> {
        Aq
    }
    type Bx<T> = Box<dyn St<Item = T> + Send>;
    struct V<T>(PhantomData<T>);
    impl<T> St for V<T> {
        type Item = T;
    }
    impl<S: St + ?Sized> St for Box<S> {
        type Item = S::Item;
    }
    trait Ex: Fu + Sized {
        fn map<U, G: FnOnce(Self::Output) -> U>(self, g: G) -> Mp<Self, G> {
            Mp(self, g)
        }
        fn is(self) -> Is<Self> {
            Is(Some(self))
        }
    }
    impl<T: Fu> Ex for T {}
    trait Sx: St + Sized {
        fn flat(self) -> Fl<Self>
        where
            Self::Item: St,
        {
            Fl(Fi(self, None))
        }
        fn bx<'a>(self) -> Box<dyn St<Item = Self::Item> + Send + 'a>
        where
            Self: Send + 'a,
        {
            Box::new(self)
        }
    }
    impl<T: St> Sx for T {}
    fn go(l: Bx<u8>) -> Bx<u8> {
        let k = 3;
        let f = acq().map(move |p| {
            let s = l;
            let _x = p.unwrap() + k;
            Pw(s)
        });
        f.is().flat().bx()
    }
    pub fn main() {
        go(Box::new(V::<u8>(PhantomData)));
        println!("ok");
    }
}
mod send6 {
    use std::marker::PhantomData;
    trait Fu {
        type Output;
    }
    trait St {
        type Item;
    }
    struct Mp<F, G>(F, G);
    impl<F: Fu, G: FnOnce(F::Output) -> T, T> Fu for Mp<F, G> {
        type Output = T;
    }
    struct Is<F>(Option<F>);
    impl<F: Fu> St for Is<F> {
        type Item = F::Output;
    }
    struct Fi<S, U>(S, Option<U>);
    struct Fl<S: St>(Fi<S, S::Item>);
    impl<S: St> St for Fl<S>
    where
        S::Item: St,
    {
        type Item = <S::Item as St>::Item;
    }
    struct Pw<S>(S);
    impl<S: St> St for Pw<S> {
        type Item = S::Item;
    }
    struct Aq;
    impl Fu for Aq {
        type Output = Result<u8, u16>;
    }
    fn acq() -> impl Fu<Output = Result<u8, u16>> {
        Aq
    }
    type Bx<T> = Box<dyn St<Item = T> + Send>;
    struct V<T>(PhantomData<T>);
    impl<T> St for V<T> {
        type Item = T;
    }
    impl<S: St + ?Sized> St for Box<S> {
        type Item = S::Item;
    }
    trait Ex: Fu + Sized {
        fn map<U, G: FnOnce(Self::Output) -> U>(self, g: G) -> Mp<Self, G> {
            Mp(self, g)
        }
        fn is(self) -> Is<Self> {
            Is(Some(self))
        }
    }
    impl<T: Fu> Ex for T {}
    trait Sx: St + Sized {
        fn flat(self) -> Fl<Self>
        where
            Self::Item: St,
        {
            Fl(Fi(self, None))
        }
        fn bx<'a>(self) -> Box<dyn St<Item = Self::Item> + Send + 'a>
        where
            Self: Send + 'a,
        {
            Box::new(self)
        }
    }
    impl<T: St> Sx for T {}
    fn go(l: Bx<u8>) -> Bx<u8> {
        let k = 3;
        let f = acq().map(move |p| {
            let s = l;
            let _x = p.unwrap() + k;
            s
        });
        f.is().flat().bx()
    }
    pub fn main() {
        go(Box::new(V::<u8>(PhantomData)));
        println!("ok");
    }
}
mod send7 {
    use std::marker::PhantomData;
    trait Fu {
        type Output;
    }
    trait St {
        type Item;
    }
    struct Mp<F, G>(F, G);
    impl<F: Fu, G: FnOnce(F::Output) -> T, T> Fu for Mp<F, G> {
        type Output = T;
    }
    struct Is<F>(Option<F>);
    impl<F: Fu> St for Is<F> {
        type Item = F::Output;
    }
    struct Fi<S, U>(S, Option<U>);
    struct Fl<S: St>(Fi<S, S::Item>);
    impl<S: St> St for Fl<S>
    where
        S::Item: St,
    {
        type Item = <S::Item as St>::Item;
    }
    struct Pw<S>(S);
    impl<S: St> St for Pw<S> {
        type Item = S::Item;
    }
    struct Aq;
    impl Fu for Aq {
        type Output = Result<u8, u16>;
    }
    fn acq() -> impl Fu<Output = Result<u8, u16>> {
        Aq
    }
    type Bx<T> = Box<dyn St<Item = T> + Send>;
    struct V<T>(PhantomData<T>);
    impl<T> St for V<T> {
        type Item = T;
    }
    impl<S: St + ?Sized> St for Box<S> {
        type Item = S::Item;
    }
    trait Ex: Fu + Sized {
        fn map<U, G: FnOnce(Self::Output) -> U>(self, g: G) -> Mp<Self, G> {
            Mp(self, g)
        }
        fn is(self) -> Is<Self> {
            Is(Some(self))
        }
    }
    impl<T: Fu> Ex for T {}
    trait Sx: St + Sized {
        fn flat(self) -> Fl<Self>
        where
            Self::Item: St,
        {
            Fl(Fi(self, None))
        }
        fn bx<'a>(self) -> Box<dyn St<Item = Self::Item> + Send + 'a>
        where
            Self: Send + 'a,
        {
            Box::new(self)
        }
    }
    impl<T: St> Sx for T {}
    trait Os {
        fn list(&self) -> Bx<u8>;
    }
    struct Ls<T>(T);
    impl<T: Os> Os for Ls<T> {
        fn list(&self) -> Bx<u8> {
            let l = self.0.list();
            acq()
                .map(move |p| {
                    let _x = p.unwrap();
                    Pw(l)
                })
                .is()
                .flat()
                .bx()
        }
    }
    impl Os for u8 {
        fn list(&self) -> Bx<u8> {
            Box::new(V::<u8>(PhantomData))
        }
    }
    pub fn main() {
        Ls(1u8).list();
        println!("ok");
    }
}
mod fut2 {
    use std::future::Future;
    use std::pin::Pin;
    use std::task::{Context, Poll};
    trait St {
        type Item;
    }
    struct On<F>(Option<F>);
    impl<F: Future> St for On<F> {
        type Item = F::Output;
    }
    struct Fi<S, U>(S, Option<U>);
    struct Fl<S: St>(Fi<S, S::Item>);
    impl<S: St> St for Fl<S>
    where
        S::Item: St,
    {
        type Item = <S::Item as St>::Item;
    }
    impl<S: St + ?Sized> St for Box<S> {
        type Item = S::Item;
    }
    struct V;
    impl St for V {
        type Item = u8;
    }
    type Bx = Box<dyn St<Item = u8> + Send>;
    fn sl(n: u8) -> impl Future<Output = u8> {
        async move { n }
    }
    trait Sx: St + Sized {
        fn flat(self) -> Fl<Self>
        where
            Self::Item: St,
        {
            Fl(Fi(self, None))
        }
        fn bx<'a>(self) -> Box<dyn St<Item = Self::Item> + Send + 'a>
        where
            Self: Send + 'a,
        {
            Box::new(self)
        }
    }
    impl<T: St> Sx for T {}
    fn go(l: Bx) -> Bx {
        On(Some(async move {
            sl(1).await;
            th(l, move |_| 3)
        }))
        .flat()
        .bx()
    }
    struct T1(u8);
    impl T1 {
        fn go<'a>(&'a self, l: Bx) -> Box<dyn St<Item = u8> + Send + 'a> {
            let k = self.0;
            On(Some(async move {
                sl(k).await;
                th(l, move |_| k)
            }))
            .flat()
            .bx()
        }
    }
    struct Th<S, F>(S, F);
    impl<S: St, F> St for Th<S, F> {
        type Item = S::Item;
    }
    fn th<F: Fn(u8) -> u8 + Send + 'static>(l: Bx, f: F) -> impl St<Item = u8> {
        Th(l, f)
    }
    pub fn main() {
        go(Box::new(V));
        T1(1).go(Box::new(V));
        println!("ok");
    }
}
mod fut3 {
    use std::future::Future;
    use std::pin::Pin;
    use std::task::{Context, Poll};
    trait St {
        type Item;
    }
    struct On<F>(Option<F>);
    impl<F: Future> St for On<F> {
        type Item = F::Output;
    }
    struct Fi<S, U>(S, Option<U>);
    struct Fl<S: St>(Fi<S, S::Item>);
    impl<S: St> St for Fl<S>
    where
        S::Item: St,
    {
        type Item = <S::Item as St>::Item;
    }
    impl<S: St + ?Sized> St for Box<S> {
        type Item = S::Item;
    }
    struct V;
    impl St for V {
        type Item = u8;
    }
    type Bx = Box<dyn St<Item = u8> + Send>;
    fn sl(n: u8) -> impl Future<Output = u8> {
        async move { n }
    }
    trait Sx: St + Sized {
        fn flat(self) -> Fl<Self>
        where
            Self::Item: St,
        {
            Fl(Fi(self, None))
        }
        fn bx<'a>(self) -> Box<dyn St<Item = Self::Item> + Send + 'a>
        where
            Self: Send + 'a,
        {
            Box::new(self)
        }
    }
    impl<T: St> Sx for T {}
    trait Os {
        fn list(&self) -> Bx;
    }
    struct Ls<T>(T);
    struct Th<S, F>(S, F);
    impl<S: St, F> St for Th<S, F> {
        type Item = S::Item;
    }
    fn th<F: Fn(u8) -> u8 + Send + 'static>(l: Bx, f: F) -> Bx {
        Box::new(Th(l, f))
    }
    impl<T: Os> Os for Ls<T> {
        fn list(&self) -> Bx {
            let l = self.0.list();
            On(Some(async move {
                sl(1).await;
                th(l, |_| 3)
            }))
            .flat()
            .bx()
        }
    }
    impl Os for u8 {
        fn list(&self) -> Bx {
            Box::new(V)
        }
    }
    pub fn main() {
        Ls(1u8).list();
        println!("ok");
    }
}
mod coal2 {
    use std::future::Future;
    use std::marker::PhantomData;
    use std::pin::Pin;
    trait Call<A> {
        type Out;
    }
    impl<T, A, R> Call<A> for T
    where
        T: FnMut(A) -> R,
    {
        type Out = R;
    }
    trait Flow {
        type Item;
    }
    struct Bytes<'a>(PhantomData<&'a u8>);
    impl<'a> Flow for Bytes<'a> {
        type Item = u8;
    }
    struct Map<S, F>(S, F);
    impl<S: Flow, F: Call<S::Item>> Flow for Map<S, F> {
        type Item = F::Out;
    }
    struct Wrap<T>(PhantomData<T>);
    struct Order<T: Future>(Wrap<T::Output>, Option<T>);
    struct Buffered<S: Flow>(S, Order<S::Item>)
    where
        S::Item: Future;
    impl<S: Flow> Future for Buffered<S>
    where
        S::Item: Future,
    {
        type Output = u8;
        fn poll(self: Pin<&mut Self>, _: &mut std::task::Context<'_>) -> std::task::Poll<u8> {
            std::task::Poll::Ready(1)
        }
    }
    async fn co<F, E, Fut>(r: &[u8], f: F, _e: Option<E>) -> Result<u8, E>
    where
        F: Send + FnMut(u8) -> Fut,
        E: Send,
        Fut: Future<Output = Result<u8, E>> + Send,
    {
        let _ = r;
        Ok(Buffered(Map(Bytes(PhantomData), f), Order(Wrap(PhantomData), None)).await)
    }
    trait Os: Send + Sync + 'static {
        fn get<'a>(&'a self, n: u8) -> Pin<Box<dyn Future<Output = Result<u8, u8>> + Send + 'a>>;
        fn all<'a>(&'a self, r: &'a [u8]) -> Pin<Box<dyn Future<Output = Result<u8, u8>> + Send + 'a>> {
            Box::pin(async move { co(r, |n| self.one(n), None).await })
        }
    }
    trait Ox: Os {
        fn one(&self, n: u8) -> impl Future<Output = Result<u8, u8>> + Send;
    }
    impl<T: Os + ?Sized> Ox for T {
        async fn one(&self, n: u8) -> Result<u8, u8> {
            self.get(n).await
        }
    }
    pub fn main() {
        println!("ok");
    }
}
mod ord1 {
    pub struct Ga<T, N>(T, N);
    impl<T: PartialEq, N> PartialEq for Ga<T, N> {
        fn eq(&self, o: &Self) -> bool {
            self.0 == o.0
        }
    }
    impl<T: Eq, N> Eq for Ga<T, N> {}
    impl<T: PartialOrd, N> PartialOrd for Ga<T, N> {
        fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
            self.0.partial_cmp(&o.0)
        }
    }
    impl<T: Ord, N> Ord for Ga<T, N> {
        fn cmp(&self, o: &Self) -> std::cmp::Ordering {
            self.0.cmp(&o.0)
        }
    }
    pub trait Os {
        type Sz;
    }
    type Out<D> = Ga<u8, <D as Os>::Sz>;
    pub trait Dg: Os + Sized {}
    #[derive(PartialOrd, Ord)]
    pub struct Ha<D: Dg> {
        d: Out<D>,
    }
    impl<D: Dg> Eq for Ha<D> {}
    impl<D: Dg> PartialEq for Ha<D> {
        fn eq(&self, o: &Self) -> bool {
            self.d == o.d
        }
    }
    #[derive(PartialOrd, Ord)]
    pub struct Ck<D>
    where
        D: Dg,
    {
        root: Ha<D>,
        l: usize,
    }
    impl<D> Eq for Ck<D> where D: Dg {}
    impl<D> PartialEq for Ck<D>
    where
        D: Dg,
    {
        fn eq(&self, o: &Self) -> bool {
            self.root == o.root
        }
    }
    #[derive(PartialEq, Eq, PartialOrd, Ord)]
    struct X;
    impl Os for X {
        type Sz = u8;
    }
    impl Dg for X {}
    pub fn main() {
        println!("{:?}", Ck::<X> { root: Ha { d: Ga(1, 2) }, l: 1 }.partial_cmp(&Ck { root: Ha { d: Ga(1, 2) }, l: 3 }));
    }
}
mod ord4 {
    use std::cmp::Ordering;
    pub trait Os {
        type Sz;
    }
    type Out<D> = Option<(u8, std::marker::PhantomData<<D as Os>::Sz>)>;
    #[derive(PartialOrd)]
    pub struct Ha<D: Os> {
        d: Out<D>,
    }
    impl<D: Os> PartialEq for Ha<D> {
        fn eq(&self, _: &Self) -> bool {
            false
        }
    }
    fn f<D: Os + PartialOrd>(a: Ha<D>, b: Ha<D>) -> Option<Ordering> {
        a.partial_cmp(&b)
    }
    impl Os for u8 {
        type Sz = u8;
    }
    pub fn main() {
        println!("{:?}", f::<u8>(Ha { d: Some((1, std::marker::PhantomData)) }, Ha { d: None }));
    }
}
mod ord6 {
    pub trait Os {
        type Sz;
    }
    #[derive(PartialEq, PartialOrd, Eq, Ord)]
    pub struct Ha<D: Os> {
        d: Option<std::marker::PhantomData<<D as Os>::Sz>>,
    }
    #[derive(PartialEq, PartialOrd)]
    pub struct Ck<D>
    where
        D: Os,
    {
        r: Ha<D>,
    }
    impl Os for u8 {
        type Sz = u8;
    }
    pub fn main() {
        let c = || Ck::<u8> { r: Ha { d: None } };
        println!("{:?}", c() < c());
    }
}
mod lookres {
    trait Lc {
        type Output;
        type Af;
    }
    struct Ext;
    enum Er {
        A(u8),
        B,
    }
    impl Lc for u8 {
        type Output = Result<Option<Ext>, Er>;
        type Af = u8;
    }
    enum Lr<L: Lc> {
        Load(L::Af),
        Output(L::Output),
    }
    fn g<L: Lc<Output = Result<Option<Ext>, Er>>>(x: Lr<L>) -> u8 {
        match x {
            Lr::Load(_) => 1,
            Lr::Output(Ok(None)) => 2,
            Lr::Output(Ok(Some(_))) => 3,
            Lr::Output(Err(Er::A(n))) => n,
            Lr::Output(Err(Er::B)) => 5,
        }
    }
    fn f(x: Lr<u8>) -> u8 {
        match x {
            Lr::Load(_) => 1,
            Lr::Output(Ok(_)) => 3,
            Lr::Output(Err(_)) => 5,
        }
    }
    pub fn main() {
        println!("{} {} {}", g(Lr::<u8>::Output(Ok(None))), f(Lr::Load(1)), f(Lr::Output(Err(Er::B))));
    }
}
mod innerlife {
    trait A {
        type W;
        fn d();
    }
    struct F;
    macro_rules! go { ($($v:ident)*) => { const _: () = { impl<$($v,)* R> A for &'_ (dyn Fn($($v),*) -> R + '_) { type W = u8; fn d() { println!("{}", 0 $(+ { let _ = std::mem::size_of::<$v>(); 1 })*); } } }; } }
    go!();
    go!(X);
    go!(X Y);
    macro_rules! gr { ($($v:ident)*) => { const _: () = { impl<$($v,)* R> A for &'_ (dyn Fn($(&$v),*) -> R + '_) { type W = u8; fn d() { println!("ref"); } } }; } }
    gr!(X);
    pub fn main() {
        let _ = F;
        <&dyn Fn(u8) -> u8 as A>::d();
        <&dyn Fn(&u8) -> u8 as A>::d();
    }
}
mod innerlife2 {
    trait A {
        fn d(&self) -> u8;
    }
    impl<X, R> A for &dyn Fn(X) -> R {
        fn d(&self) -> u8 {
            1
        }
    }
    impl<X, R> A for &dyn Fn(&X) -> R {
        fn d(&self) -> u8 {
            2
        }
    }
    fn g<T: A>(t: T) -> u8 {
        t.d()
    }
    fn h<X>(f: &dyn Fn(X) -> X) -> u8 {
        f.d()
    }
    pub fn main() {
        let a: &dyn Fn(u8) -> u8 = &|x| x;
        let b: &dyn Fn(&u8) -> u8 = &|x| *x;
        let s: &dyn Fn(&str) -> usize = &|x| x.len();
        println!("{} {} {}", a.d(), g(b), h(a));
        let _ = s;
    }
}
mod innerlife4 {
    trait A {
        fn d(&self) -> u8;
    }
    impl<X, R> A for fn(X) -> R {
        fn d(&self) -> u8 {
            1
        }
    }
    impl<X, R> A for fn(&X) -> R {
        fn d(&self) -> u8 {
            2
        }
    }
    fn a(_: u8) {}
    fn b(_: &u8) {}
    pub fn main() {
        println!("{} {}", (a as fn(u8)).d(), (b as fn(&u8)).d());
    }
}
fn main() {
    send1::main();
    send6::main();
    send7::main();
    fut2::main();
    fut3::main();
    coal2::main();
    ord1::main();
    ord4::main();
    ord6::main();
    lookres::main();
    innerlife::main();
    innerlife2::main();
    innerlife4::main();
}
