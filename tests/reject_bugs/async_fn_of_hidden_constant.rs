// edition: 2021
#![feature(type_alias_impl_trait)]
type Hidden = impl std::fmt::Display;
#[define_opaque(Hidden)]
async fn test<const N: Hidden>() {} //~ ERROR
fn main() {}
