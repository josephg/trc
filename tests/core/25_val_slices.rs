use std::mem::{size_of_val, align_of_val}; use std::slice; use std::ptr::{self, addr_of, addr_of_mut};
extern "C" { fn putchar(c: i32) -> i32; }
fn p2(n: i64) { unsafe { if n > 9 { p2(n / 10); } putchar((n % 10) as i32 + 48); } }
fn pi(n: i64) { p2(n); unsafe { putchar(32); } }
#[repr(C, packed)] struct Pk { a: u8, b: u32 }
fn f<T>(x: &T, s: &[T]) -> usize { size_of_val(x) + 100 * size_of_val(s) + 10000 * align_of_val(s) }
const S: usize = size_of_val("hello");
const SL: &[i32] = unsafe { slice::from_raw_parts(&[7, 8, 9] as *const [i32; 3] as *const i32, 2) };
fn main() {
    pi(size_of_val(&5u16) as i64); pi(size_of_val("abc") as i64); pi(size_of_val(&[1u32, 2, 3][..2]) as i64); pi(size_of_val(&[1u32, 2, 3]) as i64);
    pi(align_of_val(&[1u32, 2][..]) as i64); pi(f(&1u16, &[1, 2, 3]) as i64); pi(S as i64); pi(SL[1] as i64); pi(SL.len() as i64);
    let g: fn(&i32) -> usize = size_of_val; pi(g(&1) as i64);
    let mut pk = Pk { a: 1, b: 77 }; pi(unsafe { addr_of!(pk.b).read_unaligned() } as i64); unsafe { ptr::addr_of_mut!(pk.b).write_unaligned(5); } pi({ pk.b } as i64); pi(pk.a as i64);
    let mut a = [1i64, 2, 3, 4]; let q = addr_of_mut!(a) as *mut i64;
    let s = unsafe { slice::from_raw_parts_mut(q.add(1), 2) }; s[1] = 50; pi(a[2]);
    let r = ptr::slice_from_raw_parts(q as *const i64, 4); pi(unsafe { (&*r)[3] }); pi(slice::from_ref(&a[1])[0]);
    let mut x = 1; slice::from_mut(&mut x)[0] = 3; pi(x);
}
