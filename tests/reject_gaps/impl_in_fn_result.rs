#![feature(impl_trait_in_fn_trait_return)] fn f() -> impl Fn(&u8) -> (impl Sized + '_) { |x| x } fn main() { f(); }
