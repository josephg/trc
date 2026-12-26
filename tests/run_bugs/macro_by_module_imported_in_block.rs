// The path of a `use` in a block may begin with a module that another `use` there names, also one further down (naga).
mod a {
    pub mod c {
        #[derive(Debug)] pub struct S(pub u8);
        macro_rules! cs { ($n:expr) => { { use $crate::a::c::S; S($n) } } }
        pub(crate) use cs;
        pub mod d { pub struct T; macro_rules! ds { () => { { use $crate::a::c::d::T; std::mem::size_of_val(&T) } } } pub(crate) use ds; }
    }
}
macro_rules! r { ($n:expr) => { { use $crate::a::c as q; use q::cs; use q::S; (cs!($n), S(7)) } } }
mod other { pub fn f() -> u8 { let x = r!(3); x.0.0 + x.1.0 } }
fn main() {
    { use c::cs; use a::c; println!("{:?}", cs!(1)); }
    { use a::c::{self, d::{self as e}}; use e::ds; use c::cs as k; println!("{:?} {}", k!(2), ds!()); }
    println!("{}", other::f());
}
