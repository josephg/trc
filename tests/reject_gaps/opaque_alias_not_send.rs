#![feature(type_alias_impl_trait, impl_trait_in_assoc_type)] type A = impl Sized; #[define_opaque(A)] fn f() -> A { 1 as *const u8 } fn s<T: Send>(_: T) {} fn main() { s(f()); }
