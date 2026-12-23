#![feature(marker_trait_attr)]
#[marker] trait M { fn f() {} } impl M for u8 { fn f() {} }
fn main() {}
