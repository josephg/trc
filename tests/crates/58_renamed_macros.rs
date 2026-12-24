// Macros that make items and have another name outside of their crate, called in bodies: `icu` hides its macros so.
//@ a.rs:
#[doc(hidden)] #[macro_export] macro_rules! __make { ($n:ty, $v:expr) => { impl $n { pub const VALUE: i64 = $v; } } }
#[doc(inline)] pub use __make as make;
pub mod inner { pub use __make as other; pub use crate::make as third; }
//@ b.rs: a
pub use a::inner::other as fourth; pub use a::make; pub use a::inner::*;
//@ main.rs: a b io
struct A; struct B; struct C; struct D; struct E;
const _: () = { use a::*; pub mod icu { pub const fn one() -> i64 { 1 } } make!(A, icu::one()); };
mod q { pub use a::inner::third as fifth; }
fn main() { a::inner::third!(B, 2); { use b::*; fourth!(C, 3); other!(D, 4); } q::fifth!(E, 5); io::n(A::VALUE); io::n(B::VALUE); io::n(C::VALUE); io::n(D::VALUE); io::n(E::VALUE); }
//@ expected
1
2
3
4
5
