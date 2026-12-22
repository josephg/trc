// E0080: a const of a generic fn in the library overflows for a type of this crate
//@ a.rs
pub trait N { const N: u32; const M: u32 = Self::N - 1; } //~+
pub fn f<T: N>(_: T) -> u32 { T::M }
//@ main.rs: a
struct L; impl a::N for L { const N: u32 = 0; }
fn main() { a::f(L); } //~
