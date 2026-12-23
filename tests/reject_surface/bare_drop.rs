fn main() { drop(1); m::n::f(); }
#[no_implicit_prelude] mod m { pub mod n { pub fn f() { drop(1); } } }
