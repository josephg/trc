use std::mem::{self, MaybeUninit}; const unsafe fn w(x: i32) -> i32 { x + 1 } const C: i32 = unsafe { w(3) }; struct S(i32); impl S { const unsafe fn m(&self) -> i32 { self.0 } const K: i32 = unsafe { S(5).m() }; }
static mut M: [i32; 3] = [1, 2, 3];
fn main() {
  unsafe { fn g() -> i32 { unsafe { w(6) } } assert!(g() == 7); } let mut a = 1; let mut b = 2; mem::swap(&mut a, &mut b); assert!(a == 2 && C == 4 && S::K == 5);
  let v: u32 = unsafe { mem::transmute(-1i32) }; assert!(v == u32::MAX); let mut u = MaybeUninit::<i32>::uninit(); u.write(4); assert!(unsafe { u.assume_init() } == 4);
  let p = &raw mut M as *mut i32; assert!(unsafe { *p.add(1) + std::ptr::read(p.add(2)) } == 5); let q = p.wrapping_add(1); unsafe { std::ptr::write(q, 9); assert!(M[1] == 9); }
  unsafe fn inner(x: *const i32) -> i32 { *x } let f = inner as unsafe fn(*const i32) -> i32; assert!(unsafe { f(q) } == 9); let c = const { unsafe { w(1) } }; assert!(c == 2);
  let z = [0u8; unsafe { w(2) } as usize]; assert!(z.len() == 3); let t = if let Some(x) = unsafe { p.as_ref() } { *x } else { 0 }; assert!(t == 1);
}
