#![allow(invalid_type_param_default)]
// Such a default is a lint of rustc, an error unless allowed, and nothing takes it.
fn both<T: Default, U: Default = u64>() -> (T, U) { Default::default() }
fn main() {
    let x: (u8, bool) = both();
    println!("{x:?}");
}
