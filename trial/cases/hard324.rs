use lab::*; struct W<T> { r: T }
fn long(s: &'static str) -> usize { s.len() } fn short(s: &str) -> usize { s.len() }
fn main() { let v: &'static str = "ab"; let f = || long(v); let g = || short(v); show!(f() + g()); let w = W { r: (v, 1u8) }; let h = || short(w.r.0); show!(h()); }
