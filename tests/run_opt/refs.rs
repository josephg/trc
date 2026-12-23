// What may be 0 though a reference is in it is not taken for one that never is.
use std::mem::{transmute, MaybeUninit, zeroed, ManuallyDrop}; use std::hint::black_box; use std::cell::Cell;
#[derive(Clone, Copy)] #[repr(transparent)] struct W<T>(T);
struct S<'a> { r: Option<&'a u8>, n: u32 }
union U<'a> { r: &'a u8, n: usize }
#[inline] fn a(x: MaybeUninit<&u8>) -> usize { unsafe { transmute(x) } }
#[inline] fn b(x: Option<&u8>) -> usize { unsafe { transmute(x) } }
#[inline] fn c(x: W<Option<&u8>>) -> usize { unsafe { transmute(x) } }
#[inline] fn d(x: Option<Box<u8>>) -> usize { unsafe { transmute(x) } }
#[inline] fn e(x: Option<W<&mut u8>>) -> usize { unsafe { transmute(x) } }
#[inline] fn f(x: ManuallyDrop<Option<&u8>>) -> usize { unsafe { transmute(x) } }
#[inline] fn g(x: &Cell<Option<&u8>>) -> bool { x.get().is_none() }
#[inline] fn h<T: Copy>(x: T) -> usize { unsafe { *(&x as *const T as *const usize) } }
#[inline] fn i(x: *const u8) -> Option<&'static u8> { unsafe { x.as_ref() } }
#[inline] fn u(n: usize) -> usize { let u = U { n }; unsafe { transmute::<U, usize>(u) } }
#[inline] fn m(n: usize) -> bool { let u: MaybeUninit<&u8> = unsafe { MaybeUninit::new(n).as_ptr().cast::<MaybeUninit<&u8>>().read() }; let p = u.as_ptr() as *const usize; unsafe { *p == 0 } }
#[inline(never)] fn all(z: usize) { unsafe {
    let o: Option<&u8> = transmute(z);
    println!("{} {} {} {} {} {}", a(transmute(z)) == 0, b(o) == 0, c(W(o)) == 0, d(transmute(z)) == 0, e(transmute(z)) == 0, f(ManuallyDrop::new(o)) == 0);
    println!("{} {} {} {} {} {}", g(&Cell::new(o)), h(o) == 0, h(W(o)) == 0, i(z as *const u8).is_none(), u(z) == 0, m(z));
    let s = S { r: o, n: z as u32 }; println!("{} {} {}", s.r.is_none(), s.n, s.r.map_or(0, |x| x as *const u8 as usize) == 0);
    let q: MaybeUninit<&u8> = MaybeUninit::zeroed(); println!("{}", a(q) == 0); let k: Option<fn()> = zeroed(); println!("{}", transmute::<_, usize>(k) == 0);
} }
fn main() { all(black_box(0)); }
