#![feature(type_alias_impl_trait, impl_trait_in_assoc_type)] trait P<X> {} trait Tr {} impl<X: Tr> P<X> for () {} type A<T> = impl P<T>; #[define_opaque(A)] fn f<T: Tr>() -> A<T> {} fn main() {}
