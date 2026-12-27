// What a constant may write to although there is a `&` around.
use std::cell::UnsafeCell;
const CELL: i32 = unsafe { let x = UnsafeCell::new(1); let p = &x as *const _ as *mut i32; *p = 5; *x.get() };
const RAW: i32 = unsafe { let mut x = 1; let r = &raw mut x; let _seen = *&x; *r = 6; x };
const MUTABLE: [u8; 3] = { let mut a = [1, 2, 3]; let m = &mut a; let l = m.len(); m[l - 1] = 9; let s: &[u8] = &a; let _ = s[0]; a };
const SWAPPED: (u8, u8) = { let mut p = (1, 2); let q = &mut p; std::mem::swap(&mut q.0, &mut q.1); let r = &p; (r.0, r.1) };
const REBORROWED: u32 = { let mut n = 3; { let m = &mut n; let r = &*m; let k = *r; *m = k + 4; } n };
const HOLDS: &(u8, Option<&str>) = &(1, Some("x"));
const fn fill(a: &mut [u8], with: &[u8]) { let mut i = 0; while i < with.len() { a[i] = with[i]; i += 1; } }
const FILLED: [u8; 4] = { let w = [7, 8]; let mut a = [0; 4]; fill(&mut a, &w); let w = &w; a[3] = w[1]; a };
const THROUGH: u8 = { let mut v = (1, 2); let r = &(&raw mut v); unsafe { (**r).1 = 8; } v.1 };
const SLICE: [u8; 2] = unsafe { let mut s = [1u8, 2]; let p = s.as_mut_ptr(); *p.add(1) = s.len() as u8 + 7; s };
struct Holder { cell: UnsafeCell<u8>, n: u8 }
impl Holder { const fn set(&self, to: u8) { unsafe { *self.cell.get() = to + self.n } } }
const HELD: u8 = { let h = Holder { cell: UnsafeCell::new(1), n: 2 }; h.set(5); h.cell.into_inner() };
fn main() {
    println!("{SLICE:?} {HELD}");
    println!("{CELL} {RAW} {MUTABLE:?} {SWAPPED:?} {REBORROWED} {HOLDS:?} {FILLED:?} {THROUGH}");
}
