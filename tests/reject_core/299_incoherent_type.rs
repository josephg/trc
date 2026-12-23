#![feature(rustc_attrs)]
impl Vec<u8> { #[rustc_allow_incoherent_impl] fn zz() {} }
fn main() {}
