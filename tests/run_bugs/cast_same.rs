extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: isize) { if n < 0 { unsafe { putchar(45); } num(-n); return; } if n > 9 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn p(n: isize) { num(n); unsafe { putchar(10); } }
struct D(isize); impl Drop for D { fn drop(&mut self) { p(self.0); } } struct A(u32, u8, u64); type B = A;
fn main() { let d = D(1); let e = d as D; p(2); drop(e); p(3); let mut f = (e2(5) as D, 1); f.0 .0 = 6; let a = A(1, 2, 3) as B; p((a.0 + a.1 as u32) as isize + a.2 as isize);
 let s = &[1u8, 2, 3] as &[u8]; p(s.len() as isize); let t = &[1u8, 2, 3] as *const [u8]; p(unsafe { (&*t).len() } as isize); let u = t as *const u8; p(unsafe { *u.add(1) } as isize); let mut m = [4u16, 5]; { let q = &mut m as *mut [u16]; let q = q as *mut u16; unsafe { *q = 9; } let r = &mut m as &mut [u16]; r[1] = 7; } p(m[0] as isize * 10 + m[1] as isize);
 let v: *const [u8] = &[1, 2]; p(unsafe { (&*v).len() } as isize); let c = "ab" as *const str as *const u8; p(unsafe { *c } as isize); let z = (1u8, 2i16) as (u8, i16); p(z.1 as isize); let b = true as bool; p(b as isize); let k = (1 as (i32) < 2) as isize; p(k); let g = () as (); g; let w = &mut 3isize; let y = w as &isize; p(*y); }
fn e2(x: isize) -> D { D(x) } fn drop<T>(_: T) {}
