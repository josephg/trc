// SPEC 4: `Name {` names a type, and variants are also types: a struct imported under a name comes before a variant that a glob brings, wherever its value comes from.
mod m {
    pub enum Set { Def, Two(i32), U, Named { b: i32 } }
    pub mod k { pub use super::super::m2::*; #[derive(Clone, Copy)] pub struct Def<T> { pub a: T } pub struct Two { pub a: i32 } pub type U = i32; }
}
mod m2 { pub use super::m::Set::*; }
mod a {
    use super::m::k::{Def, Two, U};
    impl<T: Copy> Def<T> { pub fn new(a: T) -> Self { Def { a } } }
    const C: Def<i32> = Def { a: 20 };
    pub fn run() {
        let x: U = 3; let y = Two(5); let mut t: Two = Two { a: 1 };
        println!("{} {}", x, t.a);
        if let super::m::Set::Two(q) = y { println!("{q}"); }
        let Two { a } = t; println!("{a}");
        println!("{}", match U { Def => 1, Two(_) => 2, U => 3, super::m::Set::Named { .. } => 4 });
        let Def { a } = Def::new(9); println!("{a}");
        let mut z; Two { a: z } = Two { a: 8 }; println!("{z}"); z = 1; t.a = z;
        let r: &'static Two = &Two { a: 30 }; println!("{} {} {}", t.a, r.a, C.a);
        println!("{}", match t { Two { a: 1 } | Two { a: 2 } => 1, Two { .. } => 0 });
    }
}
mod b {
    // A fn of the name does not matter either.
    use super::m::Set::*;
    #[allow(non_snake_case)] fn Named(b: i32) -> i32 { b * 2 }
    pub fn run() { let n = Named { b: Named(4) }; println!("{}", match n { Named { b } => b, _ => 0 }); }
}
fn main() { a::run(); b::run(); }
