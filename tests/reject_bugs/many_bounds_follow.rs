// What one fn says besides a long list of bounds holds in that fn only.
macro_rules! chain {
    ($first:ident) => { trait $first { type Real; fn real(&self) -> Self::Real; } };
    ($first:ident $second:ident $($rest:ident)*) => { trait $first: $second {} chain!($second $($rest)*); };
}
chain!(A00 A01 A02 A03 A04 A05 A06 A07 A08 A09 A10 A11 A12 A13 A14 A15 A16 A17 A18 A19 A20 A21 A22 A23 A24 A25 A26 A27 A28
    A29 A30 A31 A32 A33 A34 A35 A36 A37 A38 A39 A40 A41 A42 A43 A44 A45 A46 A47 A48 A49 A50 A51 A52 A53 A54 A55 A56 A57
    A58 A59 A60 A61 A62 A63 A64 A65 A66 A67 A68 A69);

fn told<T: A00<Real = u8>>(x: T) -> u8 {
    x.real()
}
fn plain<T: A00>(x: T) -> u8 {
    x.real() //~ ERROR
}
fn main() {}
