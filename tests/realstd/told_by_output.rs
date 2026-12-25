// An impl whose parameters only a bound tells, `impl<S: It<Item = Result<T, E>>, T, E> TryIt for S`, where what it tells is itself an associated type.
mod a {
    use std::future::Future;
    trait Stream {
        type Item;
        fn one(self) -> u8
        where
            Self: Sized,
        {
            1
        }
    }
    struct Once<F>(Option<F>);
    impl<F: Future> Stream for Once<F> {
        type Item = F::Output;
    }
    trait TryS: Stream {
        type Ok;
        type Error;
    }
    impl<S, T, E> TryS for S
    where
        S: ?Sized + Stream<Item = Result<T, E>>,
    {
        type Ok = T;
        type Error = E;
    }
    struct Flat<S: TryS> {
        s: S,
        n: Option<S::Ok>,
    }
    impl<S: TryS> Stream for Flat<S>
    where
        S::Ok: Stream,
    {
        type Item = <S::Ok as Stream>::Item;
    }
    struct Ad<S>(S);
    impl<S> Stream for Ad<S> {
        type Item = u8;
    }
    struct In(Vec<u8>);
    impl Stream for In {
        type Item = u8;
    }
    trait Out: Stream {}
    impl<S: Stream> Out for Ad<S> {}
    struct M {
        v: Vec<u8>,
    }
    impl M {
        fn go(self) -> Box<dyn Out<Item = u8> + Send> {
            Box::new(Ad(Flat { s: Once(Some(self.make())), n: None }))
        }
        async fn make(mut self) -> Result<Box<In>, String> {
            self.v.push(1);
            Ok(Box::new(In(self.v)))
        }
    }
    impl Stream for Box<In> {
        type Item = u8;
    }
    pub fn main() {
        let _x = M { v: vec![] }.go();
        println!("ok");
    }
}
mod gene {
    trait It {
        type Item;
    }
    trait TryI: It {
        type Ok;
    }
    impl<S, T, E> TryI for S
    where
        S: It<Item = Result<T, E>>,
    {
        type Ok = T;
    }
    struct Mk<F>(F);
    impl<F: Fn() -> R, R> It for Mk<F> {
        type Item = R;
    }
    struct H<S: TryI>(S, Option<S::Ok>);
    fn send<T: Send>(_: T) {}
    fn go<T: Send + Clone>(t: T)
    where
        T: Send,
    {
        let c = move || -> Result<T, u8> { Err(1) };
        let _ = t_(c);
    }
    fn t_<F: Fn() -> Result<T, u8> + Send, T: Send>(f: F) {
        send(H(Mk(f), None));
    }
    pub fn main() {
        go(1);
    }
}
fn main() {
    a::main();
    gene::main();
}
