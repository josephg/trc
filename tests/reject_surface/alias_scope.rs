#![feature(trait_alias)]
mod m { pub trait F { fn foo(&self) {} } impl F for u8 {} pub trait A = F; } fn main() { 1u8.foo() }
