// An `impl Iterator<Item = ..>` says what its items are, also where `Send` of a type around it is asked.
mod a {
    use std::marker::PhantomData;
    trait Native: Send + Sync + Copy {}
    trait Num {
        type Native: Native;
    }
    struct Ca<T: Num>(Vec<Vec<T::Native>>);
    struct Trust<I: Iterator<Item = J>, J> {
        i: I,
        n: usize,
    }
    impl<I: Iterator<Item = J>, J> Iterator for Trust<I, J> {
        type Item = J;
        fn next(&mut self) -> Option<J> {
            self.i.next()
        }
    }
    impl<T: Num> Ca<T> {
        fn views(&self) -> impl DoubleEndedIterator<Item = &[T::Native]> {
            self.0.iter().map(|a| a.as_slice())
        }
        fn all(&self) -> impl '_ + Send + Sync + Iterator<Item = T::Native> {
            Trust { i: self.views().flatten().map(|v| *v), n: 1 }
        }
    }
    impl Native for u8 {}
    struct U;
    impl Num for U {
        type Native = u8;
    }
    pub fn main() {
        println!("{:?}", Ca::<U>(vec![vec![1, 2], vec![3]]).all().collect::<Vec<_>>());
    }
}
mod b {
    struct Ca<T>(Vec<Vec<T>>);
    impl<T: Copy + Send + Sync> Ca<T> {
        fn views(&self) -> impl DoubleEndedIterator<Item = &[T]> {
            self.0.iter().map(|a| a.as_slice())
        }
        fn all(&self) -> impl '_ + Send + Sync + Iterator<Item = T> {
            self.views().flatten().map(|v| *v)
        }
    }
    pub fn main() {
        println!("{:?}", Ca(vec![vec![1, 2], vec![3]]).all().collect::<Vec<_>>());
    }
}
fn main() {
    a::main();
    b::main();
}
