// What raw pointers have of the traits of comparison and hashing, also those with a length or a vtable.
#![allow(warnings)]
use std::cmp::*; use std::hash::*; struct H(u64); impl Hasher for H { fn finish(&self) -> u64 { self.0 } fn write(&mut self, b: &[u8]) { for x in b { self.0 = self.0.wrapping_mul(31).wrapping_add(*x as u64); } } }
fn eq<T: ?Sized + PartialEq>(a: &T, b: &T) -> bool { a == b } fn teq<T: Eq>(a: T) {} fn po<T: PartialOrd>(a: T, b: T) -> Option<Ordering> { a.partial_cmp(&b) } fn o<T: Ord>(a: T, b: T) -> Ordering { a.cmp(&b) } fn h<T: Hash>(a: T) -> u64 { let mut h = H(1); a.hash(&mut h); h.finish() }
trait D {} impl D for u8 {} impl D for u16 {} #[derive(PartialEq, Eq, PartialOrd, Ord, Hash, Clone, Copy, Debug)] struct S<T> { p: *const T, q: *mut T }
fn main() {
    let a = [1u8, 2, 3, 4]; let mut m = [1u8, 2]; let p = &a[0] as *const u8; let q = &a[2] as *const u8; let r = &mut m[0] as *mut u8; let s = unsafe { r.add(1) }; let w = &a[..2] as *const [u8]; let w3 = &a[..3] as *const [u8]; 
    { assert!(p.max(q) == q && q.max(p) == q && p.min(q) == p && r.max(s) == s); }
    { assert!(eq(&p, &p) && !eq(&p, &q) && eq(&r, &r) && !eq(&r, &s)); teq(p); teq(r); teq(w); }
    { assert!(po(p, q) == Some(Ordering::Less) && po(s, r) == Some(Ordering::Greater)); assert!(p.partial_cmp(&p) == Some(Ordering::Equal)); }
    { assert!(o(p, q) == Ordering::Less && o(s, r) == Ordering::Greater && o(p, p) == Ordering::Equal && p.cmp(&q) == Ordering::Less); }
    { assert!(eq(&w, &w) && !eq(&w, &w3) && o(w, w3) == Ordering::Less && w < w3 && w.max(w3) == w3 && po(w3, w) == Some(Ordering::Greater)); }
    { assert!(h(p) == h(p as usize) && h(r) == h(r as usize)); assert!(h(w) == h((p as usize, 2usize))); }
    { let x = S { p, q: r }; let y = S { p: q, q: r }; assert!(x == x && x != y && x < y && x.cmp(&y) == Ordering::Less && x.max(y) == y && h(x) == h((p, r))); }
    { assert!(p.clamp(p, q) == p && std::cmp::max(p, q) == q && std::cmp::min(r, s) == r); }
    { let d: *const dyn D = &1u8; let e: *const dyn D = &a[1]; assert!(eq(&d, &d)); teq(d); let _ = o(d, e); assert!(h(d) == h(d)); }
    { assert!([p, q] == [p, q] && [p, q] < [q, p] && (p, 1) < (q, 0) && Some(p) == Some(p) && Some(p) < Some(q)); }
    { let f = <*const u8 as PartialEq>::eq; assert!(f(&p, &p)); let g = <*const u8 as Ord>::cmp; assert!(g(&p, &q) == Ordering::Less); assert!(PartialOrd::lt(&p, &q) && !PartialEq::ne(&p, &p)); assert!([p, q].iter().max() == Some(&q) && [q, p].iter().min() == Some(&p)); }
    { let c = &p; let e = &q; assert!(c < e && c != e && c.cmp(&e) == Ordering::Less && c.max(e) == e); }
    { use std::ptr::NonNull; let n = NonNull::from(&a[0]); let k = NonNull::from(&a[1]); assert!(n < k && n.max(k) == k && h(n) == h(p) && n.cmp(&k) == Ordering::Less); let x: NonNull<[u8]> = NonNull::from(&a[..2]); let y: NonNull<[u8]> = NonNull::from(&a[..3]); assert!(x < y && x.max(y) == y && h(x) == h(w)); }
    { let k = std::cmp::Reverse(p); assert!(k > std::cmp::Reverse(q)); assert!((&a as *const [u8; 4]).cmp(&(&a as *const [u8; 4])).is_eq()); }
}
