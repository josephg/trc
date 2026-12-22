struct A<const N: u8>; struct B<const N: u16>(A<N>); fn main() { }
