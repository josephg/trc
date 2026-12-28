use lab::*; struct S<F: Fn(u8) -> u8> { f: F, g: fn(u8) -> u8, h: Box<u8> }
fn id(x: u8) -> u8 { x }
fn main() { let k = 2; let s = S { f: |x| x * k, g: id, h: Box::new(1) }; show!((s.f)(3), (s.g)(4), *s.h); let r = &s; show!((r.f)(1)); }
