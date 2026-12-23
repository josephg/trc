#![feature(type_alias_impl_trait, impl_trait_in_assoc_type)] type A = impl Copy; #[define_opaque(A)] fn f() -> A { 1u8 } fn g() -> A { 2u8 } fn main() { f(); g(); }
