// Arms whose types meet in the middle: what an earlier arm gave is converted.
use std::ops::{Deref, DerefMut};
extern "C" { fn putchar(c: i32) -> i32; }
fn p(c: u8) { unsafe { putchar(c as i32); } }
struct D(u8); impl Drop for D { fn drop(&mut self) { p(b'~'); p(self.0); } }
struct B<T>(T);
impl<T> Deref for B<T> { type Target = T; fn deref(&self) -> &T { p(b'b'); &self.0 } }
impl<T> DerefMut for B<T> { fn deref_mut(&mut self) -> &mut T { p(b'B'); &mut self.0 } }
struct Str(&'static str); impl Deref for Str { type Target = str; fn deref(&self) -> &str { p(b's'); self.0 } }
fn s(x: &str) { for c in x.as_bytes().iter() { p(*c); } p(10); }
fn arms(n: u8, a: &B<Str>, b: &Str, c: &str) { let x = match n { 0 => a, 1 => a, 2 => { let _d = D(b'd'); a } 3 => { if a.0.0.len() == 1 { return; } a } _ => c }; let y = match n { 5 => a, 3 => { let _d = D(b'e'); b } _ => a }; s(y); s(x); }
fn thin(n: u8, a: &B<u8>, b: &u8, c: &mut u8) -> u8 { *(if n == 0 { a } else if n == 1 { b } else if n == 2 { c } else { &7 }) + b'0' }
fn brk(n: u8, a: &B<Str>, b: &Str, c: &str) { let mut i = 0; let x = 'o: loop { i += 1; let _d = D(b'0' + i); if i > n { break c; } loop { if i == 3 { break 'o b; } if i == 5 { break 'o a; } break; } }; p(b'0' + i); s(x); }
fn ptrs(n: u8, a: &mut u8, b: *const u8) -> u8 { let q = if n == 0 { a } else { b }; unsafe { *q } }
fn sum(n: u8, a: &[u8; 3], b: &[u8]) -> u8 { let r = if n == 0 { a } else { b }; let mut t = 0; for x in r { t += *x; } t }
fn nest(n: u8, a: &B<Str>, b: &Str, c: &str) { s(match n { 0 | 1 => if n == 0 { a } else { b }, 2 => &**b, _ => { let t = match n { 3 => b, _ => c }; t } }); }
fn cap(n: u8, a: &B<Str>, c: &str) { let f = |k: u8| { let x = if k == n { a } else { c }; x.len() as u8 }; p(b'0' + f(0)); p(b'0' + f(1)); p(10); }
fn sb<'a>(k: u8, x: &'a B<Str>) -> &'a B<Str> { p(k); x } fn ss<'a>(k: u8, x: &'a Str) -> &'a Str { p(k); x }
fn arr(a: &B<Str>, b: &Str, c: &str) { let x = [sb(b'1', a), ss(b'2', b), sb(b'3', a)]; p(b'='); s(x[0]); s(x[2]); let x = [a, c, b]; p(b'='); s(x[0]); let i = 1; let x = [&&i, &2, &3]; for v in x.iter() { p(b'0' + **v as u8); } p(10); let x = [&[1u8, 2], &[3, 4][..], &[5]]; for q in x.iter() { p(b'0' + q.len() as u8); } let x = [&mut 1u8, &2, &3]; p(b'0' + *x[0] + *x[2]); p(10); let x = [{ let _d = D(b'g'); a }, b]; s(x[0]); for k in 0u8..3 { let x = [loop { if k == 1 { break a; } if k == 2 { return; } break a; }, b]; s(x[0]); } }
fn mu(n: u8, a: &mut B<u8>, b: &mut u8) { let r = if n == 0 { a } else { b }; *r += 1; }
fn main() {
    let (a, b) = (B(Str("abc")), Str("de"));
    for i in 0u8..6 { arms(i, &a, &b, "f"); brk(i, &a, &b, "f"); nest(i, &a, &b, "f"); p(thin(i, &B(1), &2, &mut 3)); p(10); }
    arms(3, &B(Str("x")), &b, "f"); cap(0, &a, "gh"); cap(1, &a, "gh");
    arr(&a, &b, "f");
    p(ptrs(0, &mut b'x', &b'y')); p(ptrs(1, &mut b'x', &b'y')); p(b'0' + sum(0, &[1, 2, 3], &[4, 1])); p(b'0' + sum(1, &[1, 2, 3], &[4, 1])); p(10);
    let (mut x, mut y) = (B(1), 5); mu(0, &mut x, &mut y); mu(1, &mut x, &mut y); p(b'0' + x.0); p(b'0' + y); p(10);
}
