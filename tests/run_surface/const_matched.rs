// edition: 2024
// Patterns in const fns, addresses of fns in statics, operands that are dropped by a way out.
use std::sync::atomic::*;
fn det() {} static P: AtomicPtr<()> = AtomicPtr::new(det as fn() as *mut ());
#[derive(PartialEq, Eq, Clone, Copy)] struct K(u8, u8);
const K1: K = K(1, 1);
const fn n(s: &str) -> u8 { match s.as_bytes() { b"a" => 1, b"bc" => 2, _ => 3 } }
const fn b(s: &[u8]) -> u8 { match s { b"ab" => 1, [b'x', ..] => 2, _ => 3 } }
const fn k(x: K) -> bool { matches!(x, K1) }
const R: [u8; 5] = [n("a"), n("bc"), n("q"), b(b"ab"), b(b"xy")];
const KS: (bool, bool) = (k(K(1, 1)), k(K(1, 2)));
fn f(s: String, _: ()) { println!("{}", s) }
struct D(u8); impl Drop for D { fn drop(&mut self) { println!("d{}", self.0) } }
fn g(x: bool) -> u8 { for i in 0..2 { f(format!("a{}", i), if x { std::mem::forget((D(i), D(9), if i == 1 { return 4 } else { continue })) }); } 5 }
fn main() { println!("{:?} {:?} {}", R, KS, P.load(Ordering::Relaxed).is_null()); println!("{}", g(false)); println!("{}", g(true)); }
