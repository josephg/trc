// An impl that another could only meet by a type that contains itself does not conflict with it.
#![allow(dead_code)]
mod m0 { struct N<T>(T); trait Fr<T> { } trait In<T> {} trait Tr<T> { fn n(&self) -> u8 { 1 } } impl<T> Fr<T> for T {} impl<T, U: Fr<T>> In<U> for T {} impl<T, U: In<T>> Tr<U> for T {}
    impl<'a, T> Tr<&'a [T]> for &'a [N<T>] { fn n(&self) -> u8 { 2 } } pub fn run() { let a = [N(1u8)]; let r: &[N<u8>] = &a; assert!(Tr::<&[u8]>::n(&r) == 2); } }
mod m1 { struct N<T>(T); trait Fr<T> { } trait In<T> {} trait Tr<T> { fn n(&self) -> u8 { 1 } } impl<T> Fr<T> for T {} impl<T, U: Fr<T>> In<U> for T {} impl<T, U: In<T>> Tr<U> for T {}
    impl<'a, T> Fr<&'a N<T>> for &'a T {} impl<'a, T> Tr<&'a [T]> for &'a [N<T>] {}  }
mod m2 { struct N<T>(T); trait Fr<T> { } trait In<T> {} trait Tr<T> { fn n(&self) -> u8 { 1 } } impl<T> Fr<T> for T {} impl<T, U: Fr<T>> In<U> for T {} impl<T, U: In<T>> Tr<U> for T {}
    impl<'a, T> Tr<[T; 2]> for [N<T>; 2] {}  }
mod m3 { struct N<T>(T); trait Fr<T> { } trait In<T> {} trait Tr<T> { fn n(&self) -> u8 { 1 } } impl<T> Fr<T> for T {} impl<T, U: Fr<T>> In<U> for T {} impl<T, U: In<T>> Tr<U> for T {}
    impl<T> Tr<(T,)> for (N<T>,) {}  }
mod m4 { struct N<T>(T); trait Fr<T> { } trait In<T> {} trait Tr<T> { fn n(&self) -> u8 { 1 } } impl<T> Fr<T> for T {} impl<T, U: Fr<T>> In<U> for T {} impl<T, U: In<T>> Tr<U> for T {}
    impl<T> Fr<N<T>> for T {} impl<'a, T> Tr<&'a [T]> for &'a [N<T>] {}  }
fn main() { m0::run(); }
