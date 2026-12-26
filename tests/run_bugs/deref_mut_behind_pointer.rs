// A change behind a pointer that is in what `Deref` leads to calls `deref_mut`, as rustc does, though only the pointer is
// read there.
use std::ops::{Deref, DerefMut};
struct L { f: *mut [u8; 2], b: Box<[u8; 2]>, r: &'static mut [u8; 2], p: *mut Self }
struct G<T>(T, std::cell::Cell<u32>);
impl<T> Deref for G<T> { type Target = T; fn deref(&self) -> &T { self.1.set(self.1.get() + 1); &self.0 } }
impl<T> DerefMut for G<T> { fn deref_mut(&mut self) -> &mut T { self.1.set(self.1.get() + 100); &mut self.0 } }
fn mk(x: *mut [u8; 2]) -> L { L { f: x, b: Box::new([0; 2]), r: Box::leak(Box::new([0; 2])), p: std::ptr::null_mut() } }
fn main() { unsafe {
    let x: *mut [u8; 2] = Box::leak(Box::new([0u8; 2]));
    let mut s = G(mk(x), Default::default()); let mut n = 0;
    let mut p = |s: &G<L>, what: &str| { println!("{what} {}", s.1.get() - n); n = s.1.get(); };
    (*s.f)[0] = 1; p(&s, "index of raw");
    *s.f = [1, 2]; p(&s, "raw");
    let _ = &mut *s.f; p(&s, "&mut raw");
    let _ = &raw mut *s.f; p(&s, "&raw mut raw");
    let _ = &*s.f; p(&s, "& raw");
    let _ = &raw const *s.f; p(&s, "&raw const");
    let _ = &mut (*s.f)[1]; p(&s, "&mut index");
    (*s.f)[0] += 1; p(&s, "+=");
    (&mut *s.f).len(); p(&s, "method"); (*s.f).swap(0, 1); p(&s, "autoref mut"); (*s.f).len(); p(&s, "autoref");
    let ref mut q = *s.f; q[0] = 1; p(&s, "ref mut");
    match *s.f { [ref mut a, _] => *a = 2 } p(&s, "match ref mut");
    (*s.b)[0] = 1; p(&s, "box"); (*s.r)[0] = 1; p(&s, "ref"); s.b[0] = 1; p(&s, "box auto"); s.r.swap(0, 1); p(&s, "ref auto");
    s.p = &mut s.0; p(&s, "field"); (*(*s.p).p).b[0] = 1; p(&s, "twice"); (*s.p).r[1] = 1; p(&s, "raw then ref");
    let y = (*s.f)[0]; p(&s, "read"); let _ = y; let z = *s.f; let _ = z; p(&s, "copy");
    let mut c = || { (*s.f)[0] = 1; }; c(); p(&s, "closure");
} }
