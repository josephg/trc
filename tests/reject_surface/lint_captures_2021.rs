// flags: --edition 2018
#![deny(rust_2021_incompatible_closure_captures)] struct D; impl Drop for D { fn drop(&mut self) {} } fn main() { let t = (D, D); let c = || { let _t = t.0; }; c(); }
