#![allow(dead_code)]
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
}
