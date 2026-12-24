#![feature(type_alias_impl_trait, impl_trait_in_assoc_type)] type A<T, U> = impl Sized; #[define_opaque(A)] fn f<T>(x: T) -> A<T, T> { x } fn main() { f(1); }
