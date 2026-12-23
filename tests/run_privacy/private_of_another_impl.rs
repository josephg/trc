// A private item of an impl that is not for the type does not stand in the way.
struct Bx<T>(T); trait Num {} impl Num for u8 {}
mod a { use super::*; impl<T: Num> Bx<T> { pub const N: u8 = 1; pub fn f() -> u8 { 1 } } impl Bx<String> { const N: u8 = 2; fn f() -> u8 { 2 } } pub fn g() -> u8 { Bx::<String>::N + Bx::<String>::f() } }
fn main() { println!("{} {} {}", Bx::<u8>::N, Bx::<u8>::f(), a::g()); }
