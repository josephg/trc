// Closures that capture the content of a box, or what a reference points to, which has a length or a vtable. Their size is that of two words.
use std::pin::Pin;
trait T { fn g(&self) -> usize; fn h(&mut self); }
struct N(usize); impl T for N { fn g(&self) -> usize { self.0 } fn h(&mut self) { self.0 += 1; } }
struct S<'a> { b: Box<dyn T>, s: &'a str, t: &'a [i64], v: Box<[i64]>, st: Box<str> }
fn main() {
    let v: Box<[i64]> = Box::new([1, 2, 3]); let f = || v.len(); assert_eq!(f(), 3); let f = || v[1]; assert_eq!(f(), 2); let f = || (*v).iter().count(); assert_eq!(f(), 3);
    let mut v = v; { let mut f = || v[1] = 7; f(); } assert_eq!(v[1], 7); { let mut f = || for x in v.iter_mut() { *x += 1; }; f(); } assert_eq!(v[0], 2);
    let mut s = S { b: Box::new(N(5)), s: "hello", t: &[1, 2, 3, 4], v: Box::new([9; 5]), st: Box::from("abcd") };
    let f = || s.b.g() + s.s.len() + s.t.len() + s.v.len() + s.st.len(); assert_eq!(f(), 5 + 5 + 4 + 5 + 4);
    let f = || { let g = || s.b.g() + s.v.len(); g() + s.st.len() }; assert_eq!(f(), 14);
    let f = || { let (a, b): (&str, &[i64]) = (&*s.s, &*s.t); a.len() + b.len() }; assert_eq!(f(), 9);
    { let mut f = || { let mut g = || s.b.h(); g(); g(); s.b.h(); }; f(); } assert_eq!(s.b.g(), 8);
    let mut p: Pin<Box<dyn T>> = Box::pin(N(4)); let f = || p.g(); assert_eq!(f(), 4); let f = || p.as_ref().get_ref().g(); assert_eq!(f(), 4); let _ = &mut p;
    let r = &s; let f = || r.b.g() + r.v.len(); assert_eq!(f(), 13); let r = &mut s; { let mut f = || { r.b.h(); r.v[0] = 1; }; f(); } assert_eq!(r.b.g() + r.v[0] as usize, 10);
    let bb: Box<Box<dyn T>> = Box::new(Box::new(N(6))); let f = || bb.g(); assert_eq!(f(), 6); let f = || (**bb).g(); assert_eq!(f(), 6);
    let q: &Box<dyn T> = &bb; let f = || q.g(); assert_eq!(f(), 6); let c: Box<dyn Fn() -> usize> = Box::new(|| 8); let f = || c(); assert_eq!(f(), 8); let f = || { let g = || c() + 1; g() }; assert_eq!(f(), 9);
    sizes();
}
struct Z { b: Box<dyn T>, v: Box<[u8]>, c: Box<N> }
fn sizes() {
    let s = Z { b: Box::new(N(1)), v: Box::new([1, 2]), c: Box::new(N(2)) };
    let f = || s.b.g(); assert!(std::mem::size_of_val(&f) == 2 * std::mem::size_of::<usize>()); f(); let f = || s.v.len(); assert!(std::mem::size_of_val(&f) == 2 * std::mem::size_of::<usize>()); f(); let f = || s.v[0]; assert!(std::mem::size_of_val(&f) == 2 * std::mem::size_of::<usize>()); f(); let f = || s.c.0; assert!(std::mem::size_of_val(&f) == 1 * std::mem::size_of::<usize>()); f(); let f = || &s.b; assert!(std::mem::size_of_val(&f) == 1 * std::mem::size_of::<usize>()); f(); let f = || { let g = || s.b.g(); assert!(std::mem::size_of_val(&g) == 2 * std::mem::size_of::<usize>()); g() + s.v.len() }; assert!(std::mem::size_of_val(&f) == 4 * std::mem::size_of::<usize>()); f();
    let r = &s; let f = || r.b.g() + r.v.len(); assert!(std::mem::size_of_val(&f) == 4 * std::mem::size_of::<usize>()); f(); let b = Box::new(Box::new(N(1)) as Box<dyn T>); let f = || b.g(); assert!(std::mem::size_of_val(&f) == 2 * std::mem::size_of::<usize>()); f(); let mut v: Box<[u8]> = Box::new([1]); let mut f = || v[0] = 1; assert!(std::mem::size_of_val(&f) == 2 * std::mem::size_of::<usize>()); f(); let f = move || r.b.g(); assert!(std::mem::size_of_val(&f) == 1 * std::mem::size_of::<usize>()); f(); let f = move || v.len(); assert!(std::mem::size_of_val(&f) == 2 * std::mem::size_of::<usize>()); f();
}
