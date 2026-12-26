// flags: --edition 2021
// The path of a macro may begin with a name that a `use` in the block gives a module: const_format.
mod made {
    macro_rules! text { ($v:expr) => {{ const LEN: usize = $v.len(); const TEXT: &str = { let _ = LEN; $v }; TEXT }}; }
    pub(crate) use text;
    pub mod deep { pub(crate) use super::text; }
}
macro_rules! same { ($($t:tt)*) => { $($t)* }; }
macro_rules! kept { ($e:expr) => { const { ($e, 1).0 } }; }
use made as outside;
fn main() {
    let a = { use made as cf; cf::text!("a") };
    let b = same!({ use made::deep as cf; cf::text!("bc") });
    println!("{a} {b} {}", kept!({ use crate::made::deep; const D: &str = "def"; deep::text!(D) }));
    { use outside as inside; println!("{}", inside::deep::text!("ghi")); }
    { use made::{self as m, deep::{self as d}}; println!("{} {}", m::text!("j"), d::text!("k")); }
}
