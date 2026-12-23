// Struct literals and patterns that name the struct by an associated type.
struct S<T, U = u16> { a: T, b: U }
struct P { a: u8 }
trait Tr { type A; fn n() -> u8; }
impl Tr for u8 { type A = S<u8, u16>; fn n() -> u8 { let s = Self::A { a: 6, b: 1 }; s.a } }
impl Tr for u16 { type A = P; fn n() -> u8 { let Self::A { a } = (Self::A { a: 9 }); a } }
fn f<T: Tr<A = S<u8>>>() -> u16 { let s = T::A { a: 3, b: 1 }; match s { T::A { a, b } => a as u16 + b } }
fn g<T: Tr<A = P>>(s: P) -> u8 { let T::A { a } = s; a }
fn main() { assert!(f::<u8>() == 4 && g::<u16>(P { a: 7 }) == 7 && u8::n() == 6 && u16::n() == 9); }
