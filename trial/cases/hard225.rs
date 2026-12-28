use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
struct P { n: u8, d: D } struct Q { a: u8, p: P } struct N { b: bool, v: Vec<u8> }
fn g(n: u8, p: P) -> u8 { n + p.d.0 }
fn h(x: N, y: bool) -> u8 { if y { x.v.len() as u8 } else { 0 } }
fn two(a: u8, b: &mut u8) -> u8 { *b = 9; a }
fn main() { let p = P { n: 1, d: D(2) }; show!(g(p.n, p)); let p = P { n: 3, d: D(4) }; let q = Q { a: p.n, p }; show!(q.a); let p = P { n: 9, d: D(10) }; let o = [Some(g(p.n, p))]; show!(o[0]); let c = N { b: true, v: Vec::new() }; let b = c.b; show!(h(c, !b)); let mut v = Vec::new(); v.push(1u8); show!(two(v[0], &mut v[0])); }
