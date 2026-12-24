#![feature(type_alias_impl_trait, impl_trait_in_assoc_type)] type A = impl Copy; #[define_opaque(A)] const X: A = 1u8; fn main() { match X { X => {} _ => {} } }
