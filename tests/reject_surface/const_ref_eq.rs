#![feature(const_trait_impl, const_closures)]
const fn t() -> impl [const] Fn() { const move || { let a: &u8 = &1; if a == &2 {} } }
fn main() {}
