// Guards that macros make, in the order in which their scopes end: the build script of private-gemm-x86.
use std::cell::{Cell, RefCell}; use std::ops::{Not, Deref};
mod defer { pub struct D<F: FnOnce()>(pub Option<F>); impl<F: FnOnce()> Drop for D<F> { fn drop(&mut self) { (self.0.take().unwrap())() } } pub fn defer<F: FnOnce()>(f: F) -> impl Drop { D(Some(f)) }
 macro_rules! df { ($($b:tt)*) => { let _guard = $crate::defer::defer(|| { $($b)* }); } } pub(crate) use df; }
struct C(RefCell<Vec<bool>>); impl C { #[track_caller] fn reg(&self, n: &str) -> usize { let mut l = self.0.borrow_mut(); for i in 0..l.len() { if !l[i] { l[i] = true; println!("take {n} {i}"); return i } } panic!() } fn drop_(&self, r: usize, n: &str) { println!("free {n} {r}"); assert!(self.0.borrow_mut()[r]); self.0.borrow_mut()[r] = false; } }
macro_rules! setup { ($c:ident) => { macro_rules! ctx { () => { $c } } } }
macro_rules! reg { ($n:ident) => { let $n = ctx!().reg(stringify!($n)); crate::defer::df!(ctx!().drop_($n, stringify!($n))); }; (&$n:ident) => { $n = ctx!().reg(stringify!($n)); crate::defer::df!(ctx!().drop_($n, stringify!($n))); } }
macro_rules! al { ($($n:ident),*) => { $(reg!($n);)* } }
fn f(c: &C, need: bool, k: usize) -> usize { setup!(c); let mask; let depth; reg!(a); al!(b1, b2); let mut s = 0;
  { reg!(tmp); s += tmp; } if need { reg!(&mask); { reg!(tmp); s += tmp + mask; } } for i in 0..k { reg!(x); if i == 1 { continue; } reg!(y); if i == 2 { break; } s += x * y; }
  reg!(&depth); match k { 0 => { reg!(q); s += q } _ => { reg!(r); s += r; } } while s > 100 { reg!(z); s -= z + 50; } s + depth + a + b1 + b2 }
fn main() { let c = C(RefCell::new(vec![false; 7])); for (n, k) in [(true, 4), (false, 0), (true, 2)] { println!("{}", f(&c, n, k)); println!("{:?}", c.0.borrow()); } let _ = Cell::new(1); }
