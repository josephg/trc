// Whether `A: Open` holds for a type that is not known is looked for among very many types. That `u16: Closed` does not
// hold says at once that the two impls are never for the same type: with the bounds in their order, each looked at to the
// end, a pair took five seconds.
trait Open {}
impl<A: Open, B: Open, C: Open> Open for (A, B, C) {}
impl<A: Open, B: Open> Open for (A, B) {}
impl<A: Open, B: Open> Open for Result<A, B> {}
impl<A: Open> Open for Vec<A> {}
impl<A: Open> Open for Option<A> {}
impl<A: Open> Open for &A {}

trait Closed {}
impl Closed for u8 {}

trait Name {
    fn name(&self) -> &'static str;
}
macro_rules! pairs {
    ($($pair:ident)*) => {$(
        struct $pair<A, B>(A, B);
        impl<A: Open, B: Closed> Name for $pair<A, B> {
            fn name(&self) -> &'static str {
                "both"
            }
        }
        impl<A> Name for $pair<A, u16> {
            fn name(&self) -> &'static str {
                stringify!($pair)
            }
        }
        println!("{}", $pair(1u8, 2u16).name());
    )*};
}
fn main() {
    pairs!(P0 P1 P2 P3 P4 P5 P6 P7 P8 P9 P10 P11 P12 P13 P14 P15 P16 P17 P18 P19 P20 P21 P22 P23 P24 P25 P26 P27 P28 P29);
}
