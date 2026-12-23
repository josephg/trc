// marker traits have no items
#![feature(min_specialization, rustc_attrs)]
#![allow(internal_features)]
#[unsafe(rustc_allow_lifetime_dependent_specialization)] trait M { fn f(); }
fn main() {}
