//@ a.rs
// The textual scope of macros in bodies of a crate that stands on others with expansions of their own.
macro_rules! make { ($f:ident $n:expr) => { pub fn $f() -> i32 { macro_rules! own { () => { $n } } own!() + 1 } } }
make!(one 1);
macro_rules! twice { ($e:expr) => { $e * 2 } }
pub fn a() -> i32 { twice!(one()) }
//@ b.rs: a
macro_rules! twice { ($e:expr) => { $e * 20 } }
macro_rules! make { ($f:ident) => { pub fn $f() -> i32 { twice!(a::a()) } } }
make!(two);
pub fn b() -> i32 { twice!(a::one()) + two() }
//@ main.rs: a b io
macro_rules! twice { ($e:expr) => { $e * 200 } }
fn main() { io::n(a::a() as i64); io::n(b::b() as i64); io::n(b::two() as i64); io::n(twice!(1)); }
//@ expected
4
120
80
200
