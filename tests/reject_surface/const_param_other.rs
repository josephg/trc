#![feature(adt_const_params)]
use std::marker::ConstParamTy;
#[derive(PartialEq, Eq, ConstParamTy)] enum E { A, B }
struct W<const X: E>;
fn main() { let _: W<{ E::A }> = W::<{ E::B }>; }
