#![feature(type_alias_impl_trait, impl_trait_in_assoc_type)] trait Tr { fn m(&self) {} } type A<T> = impl Fn(); #[define_opaque(A)] fn f<T: Tr>(x: T) -> A<T> { move || x.m() } fn main() {}
