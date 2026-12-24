#![feature(type_alias_impl_trait, impl_trait_in_assoc_type)] type A<T> = impl Sized; #[define_opaque(A)] fn f() -> A<u8> { 1u8 } fn main() { f(); }
