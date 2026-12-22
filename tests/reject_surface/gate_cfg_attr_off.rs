#![cfg_attr(not_set, feature(adt_const_params))]
#[derive(PartialEq, Eq)] enum E { V }
fn f<const I: E>() {} //~ ERROR
fn main() { f::<{ E::V }>(); }
