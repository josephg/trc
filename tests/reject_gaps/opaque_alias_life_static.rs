#![feature(type_alias_impl_trait, impl_trait_in_assoc_type)] type A<'a> = impl Sized; #[define_opaque(A)] fn f(x: &'static u8) -> A<'static> { x } fn main() { f(&1); }
