// flags: --edition 2018
#![deny(rust_2021_incompatible_closure_captures)] struct P(*mut u8); unsafe impl Send for P {} fn main() { let mut n = 1; let p = P(&mut n); let _c = move || { let _q = p.0; }; }
