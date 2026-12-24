#![feature(type_alias_impl_trait, impl_trait_in_assoc_type)] type A<'a, 'b> = impl Sized; #[define_opaque(A)] fn f<'a>(x: &'a u8) -> A<'a, 'a> { x } fn main() { f(&1); }
