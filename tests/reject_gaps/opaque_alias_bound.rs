#![feature(type_alias_impl_trait, impl_trait_in_assoc_type)] type A<T> = impl Copy; #[define_opaque(A)] fn f<T: Copy>(x: T) -> A<T> { x } fn main() { f(1); }
