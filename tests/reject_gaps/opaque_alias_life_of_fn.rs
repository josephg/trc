#![feature(type_alias_impl_trait, impl_trait_in_assoc_type)] type A<'a> = impl Sized + 'a; fn id(x: &u8) -> &u8 { x } #[define_opaque(A)] fn f() -> impl Fn(&u8) -> A<'_> { id } fn main() { f(); }
