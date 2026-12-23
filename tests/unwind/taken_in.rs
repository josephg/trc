// A panic through fns that are taken in: what each of them has is dropped in order, flags and moves included. Also with abort.
// Also with abort
use std::panic::{catch_unwind, AssertUnwindSafe};
struct D(&'static str); impl Drop for D { fn drop(&mut self) { println!("  drop {}", self.0); } }
fn check(n: u32, at: u32) -> u32 { if n == at { panic!("at {at}") } n }
fn inner(d: D, at: u32) -> D { check(1, at); let _l = D("inner local"); check(2, at); d }
fn middle(a: D, b: D, at: u32) -> (D, D) { let a = inner(a, at); check(3, at); let b = if at > 90 { drop(b); D("new b") } else { b }; check(4, at); (b, a) }
fn keep(p: &mut (D, D), at: u32) { check(5, at); p.0 = D("assigned"); check(6, at); let _q = std::mem::replace(&mut p.1, D("replaced")); check(7, at); }
fn boxed(at: u32) -> Box<(D, u32)> { let b = Box::new((D("in box"), check(8, at))); check(9, at); b }
fn some(o: Option<D>, at: u32) -> u32 { match o { Some(d) if at != 10 => { check(11, at); drop(d); check(12, at) } _ => check(10, at) } }
fn each(at: u32) { let mut v = vec![]; for i in 0..3 { v.push((D("item"), i)); check(13 + i, at); } let w: Vec<_> = v.into_iter().map(|(d, i)| { check(16 + i, at); d }).collect(); check(19, at); drop(w); }
#[inline(never)] fn all(at: u32) {
    let _o = D("outer"); let mut p = middle(D("a"), D("b"), at); keep(&mut p, at);
    let (x, _) = p; let b = boxed(at); some(Some(b.0), at); each(at); drop(x); check(20, at);
}
fn main() {
    for at in 0..22 { println!("{at}:"); let r = catch_unwind(AssertUnwindSafe(|| all(at))); println!("  {}", r.is_ok()); }
    all(5);
}
