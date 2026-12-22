// Let chains over variants told apart by niches.
//@ main.rs:; --edition 2024
#![allow(warnings)]
unsafe extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: u64) { if n >= 10 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn p(n: u64) { num(n); unsafe { putchar(32); } }
fn nl() { unsafe { putchar(10); } }

#[derive(Clone, Copy, PartialEq)] enum V { A(bool, u32), B(u16), C }
fn chain(a: Option<Option<bool>>, r: Option<&u8>, v: V, o: Option<&V>) -> u64 {
    if let Some(Some(x)) = a && let Some(&y) = r && x && y > 3 && let V::A(z, n) = v && z != (n == 0) { return y as u64 * 100 + n as u64; }
    if let Some(None) = a && let V::B(n @ 1..=9) = v { return n as u64; }
    if a.is_none() && let Some(b) = o && let V::A(t, k) = *b && (t || k > 5) { return 1000 + k as u64 + t as u64; }
    if let V::C = v && let None = r && let None | Some(None) = a { return 77; }
    0
}
fn looped(l: &[Option<bool>]) -> u64 { let mut i = 0; let mut s = 0; while i < l.len() && let Some(b) = l[i] { s = s * 10 + 1 + b as u64; i += 1; } s }
fn main() {
    let y = 5; let vs = [V::A(true, 0), V::A(false, 0), V::A(true, 2), V::A(false, 7), V::B(4), V::B(10), V::C];
    for a in [None, Some(None), Some(Some(false)), Some(Some(true))] { for r in [None, Some(&y)] { for v in vs { p(chain(a, r, v, Some(&v))); p(chain(a, r, v, None)); } } nl(); }
    p(looped(&[Some(true), Some(false), None, Some(true)])); nl();
}
//@ expected
1001 0 0 0 1003 0 1007 0 0 0 0 0 77 77 1001 0 0 0 1003 0 1007 0 0 0 0 0 0 0 
0 0 0 0 0 0 0 0 4 4 0 0 77 77 0 0 0 0 0 0 0 0 4 4 0 0 0 0 
0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 
0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 500 500 502 502 0 0 0 0 0 0 0 0 
21 
