// flags: -O
// The result of a small fn is an `Option<&T>`: as one word it may be 0, though its type says `&T` inside.
use std::{hint::black_box as bb, mem::transmute};
fn get<'a>(o: &mut Option<&'a u32>) -> Option<&'a u32> { let r = *o; *o = None; r }
#[inline(never)] fn a(mut o: Option<&u32>) -> bool { let r = get(&mut o); let p: *const u32 = unsafe { transmute(r) }; p.is_null() }
union U<'a> { o: Option<&'a u32>, p: *const u32 }
#[inline(never)] fn b(mut o: Option<&u32>) -> u32 { let u = U { o: get(&mut o) }; unsafe { if u.p.is_null() { 1 } else { 2 } } }
struct W<'a>(Option<&'a u32>); impl<'a> W<'a> { fn take(&mut self) -> W<'a> { let r = W(self.0); self.0 = None; r } }
#[inline(never)] fn c(o: Option<&u32>) -> u32 { let mut w = W(o); let v = w.take(); let p = unsafe { transmute::<_, *const u32>(v.0) }; if p == std::ptr::null() { 3 } else { unsafe { *p } } }
#[inline(never)] fn d(o: Option<&u32>, n: u32) -> u32 { let mut w = W(o); let mut s = 0; for _ in 0..n { let r = w.take().0; if r.is_none() { w = W(o); } match r { Some(x) => s += *x, None => s += 100 } } s }
fn main() { let x = 5; for o in [None, Some(&x)] { println!("{} {} {} {}", a(bb(o)), b(bb(o)), c(bb(o)), d(bb(o), 4)); } }
