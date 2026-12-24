#![feature(type_alias_impl_trait, impl_trait_in_assoc_type)] type A<T> = impl Sized; #[define_opaque(A)] fn f<T, U>() -> A<T> { let _y: A<U> = 1i32; let x: A<T> = (); x } fn main() { f::<u8, u8>(); }
