// The import of this name is another module.
macro_rules! items { ($($i:item)*) => { $($i)* } }
mod w { pub mod a { items! { pub(in crate::a) fn f() {} } } }
mod v { pub mod a {} }
use v::a;
fn main() {}
