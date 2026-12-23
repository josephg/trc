macro_rules! many { ($($m:ident $t:ident $s:ident)*) => { $( pub mod $m { pub struct $s; impl super::Of<$s> for u8 {} } )* } }
many! { m0 T0 S0 m1 T1 S1 m2 T2 S2 m3 T3 S3 m4 T4 S4 m5 T5 S5 m6 T6 S6 m7 T7 S7 m8 T8 S8 m9 T9 S9 m10 T10 S10 m11 T11 S11 m12 T12 S12 m13 T13 S13 m14 T14 S14 m15 T15 S15 m16 T16 S16 m17 T17 S17 m18 T18 S18 m19 T19 S19 }
trait Of<T> {} fn main() {} mod z { impl<T: Copy> super::Of<T> for u8 {} #[derive(Clone, Copy)] pub struct C; impl super::Of<C> for u8 {} }
