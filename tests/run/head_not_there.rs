// The header of an impl names an associated type that one of the types in question does not have: it is not the impl.
mod chain {
    trait A {
        type X;
    }
    trait N {
        type Y;
    }
    struct U;
    struct V;
    struct W;
    impl A for U {
        type X = V;
    }
    impl N for V {
        type Y = u8;
    }
    impl A for W {
        type X = W;
    }
    struct Ca<T>(T);
    trait Full<T> {
        fn full(&self, x: T) -> u8;
    }
    impl<T> Full<<T::X as N>::Y> for Ca<T>
    where
        T::X: N,
        T: A,
    {
        fn full(&self, x: <T::X as N>::Y) -> u8 {
            1
        }
    }
    impl Full<bool> for Ca<W> {
        fn full(&self, x: bool) -> u8 {
            2
        }
    }
    impl Full<bool> for Ca<char> {
        fn full(&self, x: bool) -> u8 {
            3
        }
    }
    pub fn main() {
        println!("{}{}{}", Ca(W).full(true), Ca(U).full(4), Ca('a').full(true));
    }
}
mod rest {
    trait A {
        type X;
    }
    struct U;
    struct W;
    impl A for U {
        type X = u8;
    }
    struct Ca<T>(T);
    trait Full<T> {
        fn full(&self, x: T) -> u8;
    }
    trait Is<T> {
        fn is(&self) -> u8;
    }
    impl<T> Is<bool> for T
    where
        T: Full<bool>,
    {
        fn is(&self) -> u8 {
            self.full(false)
        }
    }
    impl<T, X> Full<X> for Ca<T>
    where
        T: A<X = X>,
    {
        fn full(&self, x: X) -> u8 {
            1
        }
    }
    impl Full<bool> for Ca<W> {
        fn full(&self, x: bool) -> u8 {
            2
        }
    }
    pub fn main() {
        println!("{}{}{}", Ca(W).full(true), Ca(U).full(4), Ca(W).is());
    }
}
fn main() {
    chain::main();
    rest::main();
}
