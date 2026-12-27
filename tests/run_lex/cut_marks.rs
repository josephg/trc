// What a first go in pieces has noted, `default` here, must not count when the text is read again as a whole: the string cannot be cut.
#![feature(specialization)]
#![allow(incomplete_features, dead_code)]
const TEXT: &str = r"
}
";
trait D { fn a(&self) -> u8; fn b(&self) -> u8; fn cc(&self) -> u8; fn dd(&self) -> u8; }
struct G<X>(X);
struct H0<X>(X);
impl<X> D for H0<X> {
    default fn a(&self) -> u8 { 1 }
    default fn b(&self) -> u8 { 22 + 1 }
    default fn cc(&self) -> u8 { 1 + 2 + 3 }
    default fn dd(&self) -> u8 { (4) }
}
struct H1<X>(X);
impl<X> D for H1<X> {
    default fn a(&self) -> u8 { 1 }
    default fn b(&self) -> u8 { 22 + 1 }
    default fn cc(&self) -> u8 { 1 + 2 + 3 }
    default fn dd(&self) -> u8 { (4) }
}
struct H2<X>(X);
impl<X> D for H2<X> {
    default fn a(&self) -> u8 { 1 }
    default fn b(&self) -> u8 { 22 + 1 }
    default fn cc(&self) -> u8 { 1 + 2 + 3 }
    default fn dd(&self) -> u8 { (4) }
}
struct H3<X>(X);
impl<X> D for H3<X> {
    default fn a(&self) -> u8 { 1 }
    default fn b(&self) -> u8 { 22 + 1 }
    default fn cc(&self) -> u8 { 1 + 2 + 3 }
    default fn dd(&self) -> u8 { (4) }
}
struct H4<X>(X);
impl<X> D for H4<X> {
    default fn a(&self) -> u8 { 1 }
    default fn b(&self) -> u8 { 22 + 1 }
    default fn cc(&self) -> u8 { 1 + 2 + 3 }
    default fn dd(&self) -> u8 { (4) }
}
struct H5<X>(X);
impl<X> D for H5<X> {
    default fn a(&self) -> u8 { 1 }
    default fn b(&self) -> u8 { 22 + 1 }
    default fn cc(&self) -> u8 { 1 + 2 + 3 }
    default fn dd(&self) -> u8 { (4) }
}
struct H6<X>(X);
impl<X> D for H6<X> {
    default fn a(&self) -> u8 { 1 }
    default fn b(&self) -> u8 { 22 + 1 }
    default fn cc(&self) -> u8 { 1 + 2 + 3 }
    default fn dd(&self) -> u8 { (4) }
}
trait T { type A0; type A1; type A2; type A3; type A4; type A5; type A6; type A7; type A8; type A9; type A10; type A11; type A12; type A13; type A14; type A15; fn f(&self) -> Self::A0; }
struct S0<X>(X);
impl<X> T for S0<X> { type A0 = u8; type A1 = u8; type A2 = u8; type A3 = u8; type A4 = u8; type A5 = u8; type A6 = u8; type A7 = u8; type A8 = u8; type A9 = u8; type A10 = u8; type A11 = u8; type A12 = u8; type A13 = u8; type A14 = u8; type A15 = u8; fn f(&self) -> u8 { let r: Self::A1 = 0; r } }
struct S1<X>(X);
impl<X> T for S1<X> { type A0 = u8; type A1 = u8; type A2 = u8; type A3 = u8; type A4 = u8; type A5 = u8; type A6 = u8; type A7 = u8; type A8 = u8; type A9 = u8; type A10 = u8; type A11 = u8; type A12 = u8; type A13 = u8; type A14 = u8; type A15 = u8; fn f(&self) -> u8 { let r: Self::A1 = 1; r } }
struct S2<X>(X);
impl<X> T for S2<X> { type A0 = u8; type A1 = u8; type A2 = u8; type A3 = u8; type A4 = u8; type A5 = u8; type A6 = u8; type A7 = u8; type A8 = u8; type A9 = u8; type A10 = u8; type A11 = u8; type A12 = u8; type A13 = u8; type A14 = u8; type A15 = u8; fn f(&self) -> u8 { let r: Self::A1 = 2; r } }
struct S3<X>(X);
impl<X> T for S3<X> { type A0 = u8; type A1 = u8; type A2 = u8; type A3 = u8; type A4 = u8; type A5 = u8; type A6 = u8; type A7 = u8; type A8 = u8; type A9 = u8; type A10 = u8; type A11 = u8; type A12 = u8; type A13 = u8; type A14 = u8; type A15 = u8; fn f(&self) -> u8 { let r: Self::A1 = 3; r } }
struct S4<X>(X);
impl<X> T for S4<X> { type A0 = u8; type A1 = u8; type A2 = u8; type A3 = u8; type A4 = u8; type A5 = u8; type A6 = u8; type A7 = u8; type A8 = u8; type A9 = u8; type A10 = u8; type A11 = u8; type A12 = u8; type A13 = u8; type A14 = u8; type A15 = u8; fn f(&self) -> u8 { let r: Self::A1 = 4; r } }
struct S5<X>(X);
impl<X> T for S5<X> { type A0 = u8; type A1 = u8; type A2 = u8; type A3 = u8; type A4 = u8; type A5 = u8; type A6 = u8; type A7 = u8; type A8 = u8; type A9 = u8; type A10 = u8; type A11 = u8; type A12 = u8; type A13 = u8; type A14 = u8; type A15 = u8; fn f(&self) -> u8 { let r: Self::A1 = 5; r } }
struct S6<X>(X);
impl<X> T for S6<X> { type A0 = u8; type A1 = u8; type A2 = u8; type A3 = u8; type A4 = u8; type A5 = u8; type A6 = u8; type A7 = u8; type A8 = u8; type A9 = u8; type A10 = u8; type A11 = u8; type A12 = u8; type A13 = u8; type A14 = u8; type A15 = u8; fn f(&self) -> u8 { let r: Self::A1 = 6; r } }
struct S7<X>(X);
impl<X> T for S7<X> { type A0 = u8; type A1 = u8; type A2 = u8; type A3 = u8; type A4 = u8; type A5 = u8; type A6 = u8; type A7 = u8; type A8 = u8; type A9 = u8; type A10 = u8; type A11 = u8; type A12 = u8; type A13 = u8; type A14 = u8; type A15 = u8; fn f(&self) -> u8 { let r: Self::A1 = 7; r } }
struct S8<X>(X);
impl<X> T for S8<X> { type A0 = u8; type A1 = u8; type A2 = u8; type A3 = u8; type A4 = u8; type A5 = u8; type A6 = u8; type A7 = u8; type A8 = u8; type A9 = u8; type A10 = u8; type A11 = u8; type A12 = u8; type A13 = u8; type A14 = u8; type A15 = u8; fn f(&self) -> u8 { let r: Self::A1 = 8; r } }
struct S9<X>(X);
impl<X> T for S9<X> { type A0 = u8; type A1 = u8; type A2 = u8; type A3 = u8; type A4 = u8; type A5 = u8; type A6 = u8; type A7 = u8; type A8 = u8; type A9 = u8; type A10 = u8; type A11 = u8; type A12 = u8; type A13 = u8; type A14 = u8; type A15 = u8; fn f(&self) -> u8 { let r: Self::A1 = 9; r } }
struct S10<X>(X);
impl<X> T for S10<X> { type A0 = u8; type A1 = u8; type A2 = u8; type A3 = u8; type A4 = u8; type A5 = u8; type A6 = u8; type A7 = u8; type A8 = u8; type A9 = u8; type A10 = u8; type A11 = u8; type A12 = u8; type A13 = u8; type A14 = u8; type A15 = u8; fn f(&self) -> u8 { let r: Self::A1 = 10; r } }
struct S11<X>(X);
impl<X> T for S11<X> { type A0 = u8; type A1 = u8; type A2 = u8; type A3 = u8; type A4 = u8; type A5 = u8; type A6 = u8; type A7 = u8; type A8 = u8; type A9 = u8; type A10 = u8; type A11 = u8; type A12 = u8; type A13 = u8; type A14 = u8; type A15 = u8; fn f(&self) -> u8 { let r: Self::A1 = 11; r } }
struct S12<X>(X);
impl<X> T for S12<X> { type A0 = u8; type A1 = u8; type A2 = u8; type A3 = u8; type A4 = u8; type A5 = u8; type A6 = u8; type A7 = u8; type A8 = u8; type A9 = u8; type A10 = u8; type A11 = u8; type A12 = u8; type A13 = u8; type A14 = u8; type A15 = u8; fn f(&self) -> u8 { let r: Self::A1 = 12; r } }
struct S13<X>(X);
impl<X> T for S13<X> { type A0 = u8; type A1 = u8; type A2 = u8; type A3 = u8; type A4 = u8; type A5 = u8; type A6 = u8; type A7 = u8; type A8 = u8; type A9 = u8; type A10 = u8; type A11 = u8; type A12 = u8; type A13 = u8; type A14 = u8; type A15 = u8; fn f(&self) -> u8 { let r: Self::A1 = 13; r } }
fn main() { println!("{}", TEXT.len() + H0(1).a() as usize); println!("{}", S0(0).f() + S1(0).f() + S2(0).f() + S3(0).f() + S4(0).f() + S5(0).f() + S6(0).f() + S7(0).f() + S8(0).f() + S9(0).f() + S10(0).f() + S11(0).f() + S12(0).f() + S13(0).f()); }
