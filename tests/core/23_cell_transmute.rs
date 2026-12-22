extern "C" { fn putchar(c: i32) -> i32; }
fn pi(n: i64) { unsafe { if n < 0 { putchar(45); pi(-n); return; } if n > 9 { p2(n / 10); } putchar((n % 10) as i32 + 48); putchar(32); } }
fn p2(n: i64) { unsafe { if n > 9 { p2(n / 10); } putchar((n % 10) as i32 + 48); } }
use std::cell::{Cell, UnsafeCell};
use std::marker::PhantomData;
use std::hint::black_box;
use core::mem as m;
use core::mem::size_of as so;
#[derive(Clone, Copy, PartialEq, Debug, Default)] struct Id<T> { n: u32, p: PhantomData<T> }
struct Cnt { c: Cell<i32>, u: UnsafeCell<u8> }
static mut BUF: [u8; 4] = [1, 2, 3, 4];
const fn sw(mut a: [i32; 2]) -> [i32; 2] { let (x, y) = (a[0], a[1]); a[0] = m::replace(&mut a[1], x); let _ = y; a }
const A: [i32; 2] = sw([1, 2]);
const Z: u64 = unsafe { m::zeroed::<u64>() } + 3;
const B: [u8; 4] = unsafe { m::transmute(0x04030201u32) };
const CP: [u16; 4] = unsafe { let mut a = [1, 2, 3, 4]; let p = &mut a as *mut [u16; 4] as *mut u16; core::ptr::copy(p as *const u16, p.add(1), 3); a };
const fn unalig(a: &[u8; 5]) -> u8 { unsafe { *(a as *const [u8; 5] as *const u8).add(3) } }
const U: u8 = unalig(&[1, 2, 3, 9, 5]);
fn each<T, R>(l: [T; 3], f: fn(T) -> R) -> R { let [a, _b, _c] = l; f(a) }
fn generic<T: Default>(x: &mut T) -> (T, usize) { (m::take(x), so::<T>() + so::<[T; 3]>()) }
fn main() {
    let id: Id<String2> = Id { n: 4, p: PhantomData };
    pi(so::<Id<u64>>() as i64); pi(id.n as i64);
    let c = Cnt { c: Cell::new(1), u: UnsafeCell::new(7) };
    let r = &c; r.c.set(r.c.get() + 4); let o = r.c.replace(9); pi(o as i64); pi(c.c.get() as i64);
    unsafe { *r.u.get() += 1; pi(*c.u.get() as i64); }
    pi(c.c.into_inner() as i64);
    pi(A[0] as i64); pi(A[1] as i64); pi(Z as i64); pi(B[0] as i64); pi(U as i64);
    for i in 0..4 { pi(CP[i] as i64); }
    unsafe { let p = &raw mut BUF as *mut u8; p.swap(p.add(3)); pi(*p as i64); core::ptr::write_bytes(p, 5, 2); pi(*p.add(1) as i64); pi(*p.add(2) as i64); }
    let mut x = 41u16; let (t, n) = generic(&mut x); pi(t as i64); pi(x as i64); pi(n as i64);
    pi(black_box(3)); each([1u8, 2, 3], m::drop);
    pi(unsafe { m::transmute::<fn(i64), usize>(pi) != 0 } as i64);
    pi(unsafe { m::transmute::<[u16; 2], [u8; 4]>([1, 2]) }[2] as i64);
    let s = unsafe { m::transmute::<&str, &[u8]>("abc") }; pi(s[2] as i64); pi(s.len() as i64);
    let p = &x as *const u16; pi((p.wrapping_add(3) as usize - p as usize) as i64); pi(unsafe { p.add(5).offset_from(p.add(7)) } as i64);
    pi(p.is_aligned() as i64); pi((p.cast::<u8>() as usize == p as usize) as i64);
    pi(unsafe { p.as_ref() }.is_some() as i64); pi(core::ptr::addr_eq(p, p.cast::<u8>()) as i64);
}
struct String2;
