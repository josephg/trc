// Auto traits of closures: what a captured reference points to counts.
use std::cell::*; fn s<T: Send>(_: &T) -> i32 { 1 } fn y<T: Sync>(_: &T) -> i32 { 2 }
extern "C" { fn putchar(c: i32) -> i32; } fn p(c: i32) { unsafe { putchar(c + 48); } }
struct M(Vecish, Cell<i32>); struct Vecish { a: i32 }
fn mk<T: Send + Copy>(t: T) -> impl_free::W<T> { impl_free::W(t) }
mod impl_free { #[derive(Clone, Copy)] pub struct W<T>(pub T); }
fn g<T: Sync>(t: &T) -> i32 { let f = || { let _ = t; 1 }; s(&f) + f() }
fn main() {
  let m = M(Vecish { a: 1 }, Cell::new(2)); let f = || m.0.a; p(s(&f)); p(f()); let st = "abc"; let h = || st.len(); p(s(&h)); p(h() as i32);
  let mut k = 1; { let mut i = || { k += 1; k }; p(s(&i)); p(y(&i)); p(i()); } p(g(&3)); let o = Cell::new(3); let j = move || o.get(); p(s(&j)); p(j()); p(s(&mk(&1)));
  let sl: &[i32] = &[1, 2]; let q = || sl[1]; p(s(&q)); p(q()); let b = |x: i32| { let n = || x + sl[0]; s(&n) + n() }; p(s(&b)); p(b(2));
}
