// `derive` under its path in core, imported in a module, and made by a macro.
mod m { pub(crate) use core::prelude::v1::derive; pub use core::prelude::v1::{Clone, Debug, PartialEq}; }
#[::core::prelude::v1::derive(Clone, Copy, Debug)] struct A(u8);
#[derive(PartialEq, Debug)] struct B; #[derive(Debug)] struct C;
macro_rules! k { ($($i:item)*) => { $( #[::core::prelude::v1::derive(::core::clone::Clone, ::core::marker::Copy, ::core::fmt::Debug)] $i )* } } k! { struct D { x: u8 } }
#[cfg_attr(all(), ::core::prelude::v1::derive(Debug))] struct E1;
fn main() { println!("{:?} {:?} {:?} {:?} {:?} {}", A(1), B, C, D { x: 1 }, E1, B == B); }
