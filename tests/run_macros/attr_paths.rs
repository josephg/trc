// Attributes and derives by path to where they are in the library; documentation of fields behind one with a `fn` type; attributes of what a `cfg` cuts out.
#[::core::prelude::v1::derive(::core::clone::Clone, ::core::marker::Copy, std::cmp::PartialEq)] struct A(u8);
#[std::prelude::v1::derive(core::clone::Clone, PartialEq, ::core::prelude::v1::Eq,)]
#[cfg_attr(all(), ::core::prelude::v1::derive(core::cmp::PartialOrd))] struct B { a: A }
impl PartialOrd for A { fn partial_cmp(&self, _: &A) -> Option<std::cmp::Ordering> { None } }
impl Eq for A {}
#[core::prelude::rust_2021::derive(Clone, Copy)] enum E<I> {
    Left(
        /// Power
        i64,
        /// Operator
        fn(&mut I, u8) -> u8,
        /// More
        [u8; 2],
    ),
    /// Another
    Right(
        /// Power
        i64,
    ),
}
#[no::such(thing)] #[cfg(any())] #[more::of]
fn gone() {}
#[::core::prelude::v1::test] fn t() { no_such() }
fn f(a: &mut u8, b: u8) -> u8 { *a += b; *a }
fn main() {
    let (a, mut n) = (A(1), 3);
    let b = a; assert!(a == b && B { a }.clone() == B { a: b } && !(B { a } < B { a }));
    let e = E::Left(1, f, [4, 5]); let c = e;
    if let E::Left(1, g, [x, 5]) = c { assert!(g(&mut n, x) == 7 && n == 7); } else { assert!(false); }
    if let E::Right(_) = e { assert!(false); }
}
