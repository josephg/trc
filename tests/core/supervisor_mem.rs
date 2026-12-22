use std::{mem::{self, size_of, align_of as al, MaybeUninit}, ptr::{self, NonNull}, cell::{Cell, UnsafeCell}, marker::PhantomData};
extern "C" { fn putchar(c: i32) -> i32; fn malloc(n: usize) -> *mut u8; fn free(p: *mut u8); }
fn pc(c: u8) { unsafe { putchar(c as i32); } } fn num(n: i64) { if n < 0 { pc(b'-'); return num(-n); } if n > 9 { num(n / 10); } pc(b'0' + (n % 10) as u8); } fn out(n: i64) { num(n); pc(b' '); }
struct D(i64); impl Drop for D { fn drop(&mut self) { pc(b'~'); out(self.0); } }
struct Bx<T> { p: NonNull<T>, _m: PhantomData<T> } impl<T> Bx<T> { fn new(v: T) -> Self { unsafe { let p = malloc(size_of::<T>()) as *mut T; p.write(v); Bx { p: NonNull::new(p).unwrap(), _m: PhantomData } } } fn into(self) -> T { unsafe { let v = self.p.as_ptr().read(); free(self.p.as_ptr() as *mut u8); mem::forget(self); v } } }
impl<T> std::ops::Deref for Bx<T> { type Target = T; fn deref(&self) -> &T { unsafe { self.p.as_ref() } } } impl<T> Drop for Bx<T> { fn drop(&mut self) { unsafe { ptr::drop_in_place(self.p.as_ptr()); free(self.p.as_ptr() as *mut u8); } } }
struct Vek<T> { p: *mut T, n: usize, cap: usize }
impl<T> Vek<T> { fn new() -> Self { Vek { p: ptr::null_mut(), n: 0, cap: 0 } }
    fn push(&mut self, v: T) { unsafe { if self.n == self.cap { let c = if self.cap == 0 { 2 } else { self.cap * 2 }; let q = malloc(c * size_of::<T>()) as *mut T; if !self.p.is_null() { ptr::copy_nonoverlapping(self.p, q, self.n); free(self.p as *mut u8); } self.p = q; self.cap = c; } self.p.add(self.n).write(v); } self.n += 1; }
    fn remove(&mut self, i: usize) -> T { unsafe { let v = ptr::read(self.p.add(i)); ptr::copy(self.p.add(i + 1), self.p.add(i), self.n - i - 1); self.n -= 1; v } } fn pop(&mut self) -> Option<T> { if self.n == 0 { None } else { self.n -= 1; Some(unsafe { ptr::read(self.p.add(self.n)) }) } } }
impl<T> Drop for Vek<T> { fn drop(&mut self) { while let Some(x) = self.pop() { drop(x); } unsafe { free(self.p as *mut u8); } } }
struct Node { v: Cell<i64>, next: Cell<Option<&'static Node>> } struct Rc_ { c: UnsafeCell<i64> } impl Rc_ { fn inc(&self) -> i64 { unsafe { *self.c.get() += 1; *self.c.get() } } }
fn app(f: fn() -> usize) -> i64 { f() as i64 }
fn main() {
    out(app(size_of::<u64>) + app(al::<u16>) * 10 + 20 as i64 * 100); let b = Bx::new(D(1)); out(b.0 + 10); { let c = Bx::new(D(2)); out(c.into().0); } let mut a = D(3); let old = mem::replace(&mut a, D(4)); out(old.0); { let mut z = D(5); mem::swap(&mut a, &mut z); out(a.0); } mem::forget(D(99)); pc(b'\n');
    let mut v = Vek::new(); for i in 10..17 { v.push(D(i)); } drop(v.remove(2)); out(v.n as i64); v.pop(); pc(b'|'); drop(v); let mut o = Some(7); out(mem::take(&mut o).unwrap() + o.is_none() as i64); pc(b'\n');
    let mut u: [MaybeUninit<i64>; 4] = unsafe { MaybeUninit::uninit().assume_init() }; for i in 0..4 { u[i].write(i as i64 * 3); } let w: [i64; 4] = unsafe { mem::transmute(u) }; out(w[3] + w[1]); let f: u32 = unsafe { mem::transmute([1u8, 2, 3, 4]) }; out(f as i64); let g: fn(i64) = unsafe { mem::transmute(out as *const ()) }; g(42);
    let n = Node { v: Cell::new(1), next: Cell::new(None) }; n.v.set(n.v.get() + 5); out(n.v.replace(9) + n.v.get()); let r = Rc_ { c: UnsafeCell::new(5) }; r.inc(); out(r.inc()); let mut x = [1i64, 2, 3, 4]; let p = x.as_mut_ptr(); unsafe { ptr::swap(p, p.add(3)); *p.offset(1) += 40; out(p.add(3).offset_from(p) as i64); let s = &x[1..]; out(s.iter().sum()); } out(ptr::eq(&x[0], p) as i64); let _ = n.next.take(); pc(b'\n');
}
