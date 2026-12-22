extern "C" { fn putchar(c: i32) -> i32; }
fn pi(mut n: i64) { unsafe { if n < 0 { putchar(45); n = -n; } if n > 9 { pi2(n / 10); } putchar((n % 10) as i32 + 48); putchar(32); } }
fn pi2(n: i64) { unsafe { if n > 9 { pi2(n / 10); } putchar((n % 10) as i32 + 48); } }
fn nl() { unsafe { putchar(10); } }
use std::mem::size_of;
use std::mem::{self, align_of as al, swap, replace, take, forget, needs_drop, transmute, MaybeUninit};
use std::ptr::{self, null, null_mut, NonNull};
mod re { pub use core::mem::*; pub use core::ptr::read as rd; }
struct D(i32);
impl Drop for D { fn drop(&mut self) { { unsafe { putchar(100); } unsafe { putchar(114); } unsafe { putchar(111); } unsafe { putchar(112); } pi((self.0) as i64); nl(); } } }
#[derive(Clone, Copy)] #[repr(C)] struct P { a: u8, b: u32 }
fn sz<T>() -> usize { size_of::<T>() + al::<T>() * 100 }
fn ap<R>(f: fn() -> R) -> R { f() }
const N: usize = size_of::<P>();
const M: u32 = unsafe { transmute::<i32, u32>(-1) };
static mut G: i32 = 4;
fn main() {
    { pi((size_of::<u32>()) as i64); pi((al::<u16>()) as i64); pi((N) as i64); pi((M) as i64); nl(); }
    { pi((sz::<P>()) as i64); pi((sz::<(u8, u16)>()) as i64); pi((re::size_of::<[u16; 5]>()) as i64); nl(); }
    { pi((ap(size_of::<u64>)) as i64); nl(); }
    { pi((needs_drop::<D>()) as i64); pi((needs_drop::<i32>()) as i64); pi((needs_drop::<MaybeUninit<D>>()) as i64); nl(); }
    let (mut a, mut b) = (1, 2);
    swap(&mut a, &mut b);
    { pi((a) as i64); pi((b) as i64); nl(); }
    let f: fn(&mut i32, i32) -> i32 = replace;
    { pi((f(&mut a, 9)) as i64); pi((a) as i64); nl(); }
    { pi((take(&mut a)) as i64); pi((a) as i64); nl(); }
    let mut d = D(1);
    let old = mem::replace(&mut d, D(2));
    { unsafe { putchar(111); } unsafe { putchar(108); } unsafe { putchar(100); } pi((old.0) as i64); nl(); }
    drop(old);
    forget(D(3));
    let x: [u8; 4] = unsafe { transmute(0x01020304u32) };
    { pi((x[0]) as i64); pi((x[3]) as i64); nl(); }
    let mut u: MaybeUninit<D> = MaybeUninit::uninit();
    u.write(D(5));
    let u = unsafe { u.assume_init() };
    { unsafe { putchar(117); } pi((u.0) as i64); nl(); }
    let p: *const i32 = null();
    let q: *mut i32 = null_mut();
    { pi((p.is_null()) as i64); pi((q.is_null()) as i64); nl(); }
    let mut arr = [1, 2, 3, 4, 5];
    unsafe {
        let p = arr.as_mut_ptr();
        ptr::copy(p, p.add(1), 4);
        { pi((arr[0]) as i64); pi((arr[1]) as i64); pi((arr[4]) as i64); nl(); }
        ptr::copy_nonoverlapping([7, 8].as_ptr(), p, 2);
        { pi((*p) as i64); pi((ptr::read(p.add(1))) as i64); pi((re::rd(p.offset(2))) as i64); nl(); }
        ptr::write(p, 11);
        { pi((arr[0]) as i64); pi((p.add(3).offset_from(p)) as i64); nl(); }
        G += 1;
    }
    let mut v = 5;
    let mut n = NonNull::new(&mut v as *mut i32).unwrap();
    unsafe { *n.as_mut() += 1; { pi((*n.as_ptr()) as i64); nl(); } }
    let r = &v; let s = &v;
    { pi((ptr::eq(r, s)) as i64); pi((NonNull::new(null_mut::<u8>()).is_none()) as i64); nl(); }
    unsafe { let mut z = MaybeUninit::new(D(6)); ptr::drop_in_place(z.as_mut_ptr()); }
    { unsafe { putchar(101); } unsafe { putchar(110); } unsafe { putchar(100); } nl(); }
}
